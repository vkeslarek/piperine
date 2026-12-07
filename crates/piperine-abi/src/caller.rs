//! The solver side of a call (abi.md §2, §3, §7 "One path"): a `DeviceHandle` owns
//! one instance of a `Module` and calls it through the module's pointers,
//! building the frames of abi.md §3 from checked slices. Both sub-solvers call
//! every device through it, whatever produced the `Module`.

use std::any::Any;
use std::ffi::c_void;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use crate::device::{Access, DeviceFlow};
use crate::raw::{self, Host, CallInstance, List, CallModule, NOTE_TEXT, Note, RawShape, CallValue, status};

/// A call that did not return `OK` (or `FINISH` from a reaction).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallError {
    /// `FAULT` or `RESHAPE` (or the unknown status a device returned).
    pub status: u32,
    /// The note's code.
    pub code: u32,
    /// The note's text.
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
    /// Converts a device status and note into a caller error, truncating text to the note's capacity.
    fn from_note(s: u32, note: &Note) -> CallError {
        let len = (note.len as usize).min(NOTE_TEXT);
        CallError { status: s, code: note.code, message: String::from_utf8_lossy(&note.text[..len]).into_owned() }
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

/// The status of a call (ABI §8), as a consumer matches on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallStatus {
    /// The call did what was asked.
    Ok,
    /// The call failed; the note says why.
    Fault,
    /// The instance needs another shape for the values it was given.
    Reshape,
    /// A reaction ends the run after the present instant.
    Finish,
}

impl CallStatus {
    /// Every status, in the order of their constants.
    const ALL: [CallStatus; 4] = [CallStatus::Ok, CallStatus::Fault, CallStatus::Reshape, CallStatus::Finish];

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

/// One commit a reaction made, as the solver receives it (abi.md §6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CallerCommit<'a> {
    /// Index of the reaction's declared statement.
    pub statement: u32,
    /// The element of an array pin the commit names (`Host.commit_element`); `None` for one carrier.
    pub element: Option<u64>,
    /// Byte offset within the statement's declared range.
    pub offset: u32,
    /// Bytes committed to the target.
    pub bytes: &'a [u8],
    /// Delay in seconds before the commit is due.
    pub after: f64,
}

/// What a host serves an [`ArrayView`](raw::ArrayView) from: the elements of one array pin at the call's snapshot.
pub trait ElementSource {
    /// The number of elements.
    fn count(&self) -> u64;
    /// The bytes of one element.
    fn size(&self) -> u32;
    /// The bytes of `element` for `part` (`VALUE`, `PREVIOUS` or `CHANGED`, one byte): valid until the call ends.
    fn element(&self, element: u64, part: u32) -> &[u8];
}

/// An [`ElementSource`] made into the view a `WHOLE` read cell holds. The view points into this handle, so the
/// handle stays where it is (boxed) until the `react` call that reads the view returns.
pub struct ViewHandle<'a> {
    source: &'a dyn ElementSource,
}

impl<'a> ViewHandle<'a> {
    /// A handle serving `source`.
    pub fn new(source: &'a dyn ElementSource) -> ViewHandle<'a> {
        ViewHandle { source }
    }

    /// The view of the source: its `count` and `size`, reading through `source`.
    pub fn view(&self) -> raw::ArrayView {
        raw::ArrayView {
            context: (&self.source as *const &dyn ElementSource).cast::<c_void>(),
            count: self.source.count(),
            size: self.source.size(),
            read: Self::read,
        }
    }

    /// `ArrayView.read`: the bytes of one element, from the source `context` points at.
    unsafe extern "C" fn read(context: *const c_void, element: u64, part: u32) -> *const u8 {
        // SAFETY: `context` is the `source` field of a live `ViewHandle` (`view` above), kept in place until the
        // `react` call that reads the view returns (abi.md §3.1).
        let source = unsafe { *context.cast::<&dyn ElementSource>() };
        source.element(element, part).as_ptr()
    }
}

/// One live instance of a module.
///
/// `DeviceHandle` is `Send`: calls on different instances may run on different
/// threads (abi.md §12). No two calls on one instance may overlap (abi.md §12
/// "Threads"): [`share`](DeviceHandle::share)d handles of one instance take a lock
/// for the length of each call, so they are `Sync` too.
#[derive(Debug)]
pub struct DeviceHandle {
    inner: std::sync::Arc<Inner>,
}

/// The instance behind every share of one handle.
#[derive(Debug)]
struct Inner {
    module: &'static CallModule,
    instance: *mut CallInstance,
    shape: *const RawShape<'static>,
    /// The cell lengths of each function, computed once at `create`.
    frames: Vec<FunctionFrame>,
    /// Calls on one instance never overlap (abi.md §12 "Threads"): shares of a
    /// handle take this for the length of each `evaluate` and `react`. It holds the pointer lists
    /// an `evaluate` builds, so a call after the first allocates nothing.
    calls: std::sync::Mutex<EvalBuffers>,
}

/// The byte length of every cell a function reads and writes, from the shape, computed once.
/// `None` when a cell breaks a rule `validate` checks; the first `evaluate` of the function
/// reports it, as it always has.
#[derive(Debug)]
struct FunctionFrame {
    cells: Option<(Box<[usize]>, Box<[usize]>)>,
}

impl FunctionFrame {
    /// The frame of function `f` of `shape`.
    fn of(shape: &RawShape<'_>, f: &raw::ShapeFunction<'_>) -> Self {
        let reads = shape.cell_lens_of(&f.reads, &f.elements, Access::FunctionRead);
        let writes = shape.cell_lens(&f.writes, Access::FunctionWrite);
        Self { cells: reads.zip(writes).map(|(reads, writes)| (reads.into(), writes.into())) }
    }
}

/// The pointer lists of one `evaluate` frame, kept between calls so that building them allocates
/// only while they grow.
#[derive(Debug, Default)]
struct EvalBuffers {
    input: Vec<*const u8>,
    output: Vec<*mut u8>,
}

// SAFETY: abi.md §12 "Calls on different instances may run on different
// threads": the instance is only called while `calls` is held, so no two calls
// on it overlap whichever share or thread makes them.
unsafe impl Send for Inner {}
// SAFETY: as for `Send`; `calls` serializes every call through a shared reference.
unsafe impl Sync for Inner {}

/// The data of the `Host` a `react` call passes: the solver's closure, and a
/// panic it raised, resumed once the device has returned.
struct Trampoline<'f> {
    commit: &'f mut dyn FnMut(CallerCommit<'_>) -> u32,
    panic: Option<Box<dyn Any + Send>>,
}

impl Trampoline<'_> {
    /// Hands one commit to the solver's closure: a panic it raises is kept (resumed once the device returned) and
    /// the device is answered `FAULT` (abi.md §12).
    ///
    /// # Safety
    ///
    /// `data` is the `Trampoline` of the live `react` call and `bytes` holds `len` bytes.
    unsafe fn deliver(
        data: *mut c_void,
        statement: u32,
        element: Option<u64>,
        offset: u32,
        len: u32,
        bytes: *const u8,
        after: f64,
    ) -> u32 {
        // SAFETY: abi.md §3 React: `host_data` is what `DeviceHandle::react` passed, a
        // live `Trampoline` for this call.
        let t = unsafe { &mut *data.cast::<Trampoline<'_>>() };
        if t.panic.is_some() {
            return status::FAULT;
        }
        let bytes: &[u8] = if len == 0 {
            &[]
        } else {
            // SAFETY: abi.md §2 entry 6: `bytes` holds `len` bytes for this call.
            unsafe { core::slice::from_raw_parts(bytes, len as usize) }
        };
        let commit = &mut t.commit;
        match catch_unwind(AssertUnwindSafe(|| commit(CallerCommit { statement, element, offset, bytes, after }))) {
            Ok(s) => s,
            Err(payload) => {
                t.panic = Some(payload);
                status::FAULT
            }
        }
    }
}

/// `Host.commit`.
unsafe extern "C" fn trampoline(data: *mut c_void, statement: u32, offset: u32, len: u32, bytes: *const u8, after: f64) -> u32 {
    // SAFETY: as `deliver` requires; the device passes what `react` handed it (abi.md §2 entry 6).
    unsafe { Trampoline::deliver(data, statement, None, offset, len, bytes, after) }
}

/// `Host.commit_element`.
unsafe extern "C" fn element_trampoline(
    data: *mut c_void,
    statement: u32,
    element: u64,
    offset: u32,
    len: u32,
    bytes: *const u8,
    after: f64,
) -> u32 {
    // SAFETY: as for `trampoline`.
    unsafe { Trampoline::deliver(data, statement, Some(element), offset, len, bytes, after) }
}

impl DeviceHandle {
    /// Creates an instance with initial values `(PARAM pin, bytes)`.
    pub fn create(module: &'static CallModule, values: &[(u32, &[u8])]) -> Result<DeviceHandle, CallError> {
        let values: Vec<CallValue> = values
            .iter()
            .map(|(pin, b)| CallValue { pin: *pin, bytes: raw::Bytes::from_slice(b) })
            .collect();
        let mut note = Note::EMPTY;
        // SAFETY: abi.md §2 entry 2: `module` is a live module; `values` and
        // `note` live for the call.
        let made = unsafe { (module.create)(module, List::from_slice(&values), &mut note) };
        if made.status != status::OK || made.instance.is_null() || made.shape.is_null() {
            return Err(CallError::from_note(made.status, &note));
        }
        // SAFETY: abi.md §9: the shape lives until the last instance created with it is destroyed.
        let shape: &RawShape<'_> = unsafe { &*made.shape };
        let frames = shape.functions.iter().map(|f| FunctionFrame::of(shape, f)).collect();
        Ok(DeviceHandle {
            inner: std::sync::Arc::new(Inner {
                module,
                instance: made.instance,
                shape: made.shape,
                frames,
                calls: std::sync::Mutex::new(EvalBuffers::default()),
            }),
        })
    }

    /// Another handle on the same instance (one `create`, several callers: the
    /// two sub-solvers of one placement). The instance is destroyed when the
    /// last share is dropped; calls through any share are serialized.
    pub fn share(&self) -> DeviceHandle {
        DeviceHandle { inner: std::sync::Arc::clone(&self.inner) }
    }

    /// The module this instance came from.
    pub fn module(&self) -> &'static CallModule {
        self.inner.module
    }

    /// The instance's shape.
    pub fn shape(&self) -> &RawShape<'_> {
        // SAFETY: abi.md §9 "Any other shape lives until the last instance
        // created with it is destroyed": the instance lives as long as `self`.
        unsafe { &*self.inner.shape }
    }

    /// Runs function `k`. `input` holds the bytes of each read cell, `output`
    /// a buffer per written cell pre-filled with its current bytes, `seed` and
    /// `jac` one entry per declared partial (`jac` pre-zeroed). Each buffer is
    /// at least its cell's length (`RawShape::cell_lens`).
    pub fn evaluate(
        &self,
        k: u32,
        input: &[&[u8]],
        output: &mut [&mut [u8]],
        seed: &[u8],
        jac: &mut [f64],
    ) -> Result<(), CallError> {
        let (reads, writes) = self.cells(k)?;
        Self::check_cells("read", input.iter().map(|b| b.len()), reads)?;
        Self::check_cells("write", output.iter().map(|b| b.len()), writes)?;
        let mut buffers = self.inner.calls.lock().unwrap_or_else(|e| e.into_inner());
        buffers.input.clear();
        buffers.input.extend(input.iter().map(|b| b.as_ptr()));
        buffers.output.clear();
        buffers.output.extend(output.iter_mut().map(|b| b.as_mut_ptr()));
        self.invoke(k, &buffers, seed, jac)
    }

    /// [`evaluate`](Self::evaluate) over cells kept the way a caller that calls the same function every
    /// iteration keeps them: `input` is the bytes of every read cell one after the other, each
    /// as long as its cell, and `output` is one buffer per written cell. Nothing is allocated
    /// once the handle has made a call.
    pub fn evaluate_packed(
        &self,
        k: u32,
        input: &[u8],
        output: &mut [Vec<u8>],
        seed: &[u8],
        jac: &mut [f64],
    ) -> Result<(), CallError> {
        let (reads, writes) = self.cells(k)?;
        let wanted: usize = reads.iter().sum();
        if input.len() < wanted {
            return Err(CallError::frame(format!("{} input bytes for {wanted} bytes of read cells", input.len())));
        }
        Self::check_cells("write", output.iter().map(Vec::len), writes)?;
        let mut buffers = self.inner.calls.lock().unwrap_or_else(|e| e.into_inner());
        buffers.input.clear();
        let mut at = 0;
        for len in reads {
            buffers.input.push(input[at..].as_ptr());
            at += len;
        }
        buffers.output.clear();
        buffers.output.extend(output.iter_mut().map(|b| b.as_mut_ptr()));
        self.invoke(k, &buffers, seed, jac)
    }

    /// The lengths of the cells function `k` reads and writes.
    fn cells(&self, k: u32) -> Result<(&[usize], &[usize]), CallError> {
        let Some(frame) = self.inner.frames.get(k as usize) else {
            return Err(CallError::frame(format!("function {k} does not exist")));
        };
        match &frame.cells {
            Some((reads, writes)) => Ok((reads, writes)),
            None => Err(CallError::frame(format!("function {k} names a cell its shape does not have"))),
        }
    }

    /// Calls function `k` with the pointers in `buffers`, whose cells the caller checked.
    fn invoke(&self, k: u32, buffers: &EvalBuffers, seed: &[u8], jac: &mut [f64]) -> Result<(), CallError> {
        let n = self.shape().functions.get(k as usize).map_or(0, |f| f.partials.len());
        if seed.len() != n || jac.len() != n {
            return Err(CallError::frame(format!(
                "function {k} declares {n} partials; seed has {}, jac {}",
                seed.len(),
                jac.len()
            )));
        }
        let mut note = Note::EMPTY;
        let frame = raw::CallEval {
            size: size_of::<raw::CallEval>() as u32,
            input: buffers.input.as_ptr(),
            output: buffers.output.as_ptr(),
            seed: seed.as_ptr(),
            jacobian: jac.as_mut_ptr(),
            note: &mut note,
        };
        // SAFETY: abi.md §3 Eval "Every pointer is non-null and has the length
        // the shape says": the caller checked the cells against the function's, and the
        // buffers are locked for the call.
        match unsafe { (self.inner.module.eval)(self.inner.instance, k, &frame) } {
            status::OK => Ok(()),
            s => Err(CallError::from_note(s, &note)),
        }
    }

    /// Runs reaction `k`. `input` holds the bytes of each read cell; `commit`
    /// receives each commit the reaction makes and returns its status.
    pub fn react(
        &mut self,
        k: u32,
        input: &[&[u8]],
        commit: &mut dyn FnMut(CallerCommit<'_>) -> u32,
    ) -> Result<DeviceFlow, CallError> {
        let shape = self.shape();
        let Some(r) = shape.reactions.get(k as usize) else {
            return Err(CallError::frame(format!("reaction {k} does not exist")));
        };
        let Some(reads) = shape.cell_lens_of(&r.reads, &r.elements, Access::ReactionRead) else {
            return Err(CallError::frame(format!("reaction {k} names a cell its shape does not have")));
        };
        Self::check_cells("read", input.iter().map(|b| b.len()), &reads)?;
        let input: Vec<*const u8> = input.iter().map(|b| b.as_ptr()).collect();
        let host = Host { size: size_of::<Host>() as u32, commit: trampoline, commit_element: element_trampoline };
        let mut data = Trampoline { commit, panic: None };
        let mut note = Note::EMPTY;
        let frame = raw::CallReact {
            size: size_of::<raw::CallReact>() as u32,
            input: input.as_ptr(),
            host: &host,
            host_data: (&mut data as *mut Trampoline<'_>).cast::<c_void>(),
            note: &mut note,
        };
        // SAFETY: abi.md §3 React: `input` matches the reaction's reads
        // (checked above); `host` and `data` outlive the call.
        let s = {
            let _calls = self.inner.calls.lock().unwrap_or_else(|e| e.into_inner());
            unsafe { (self.inner.module.react)(self.inner.instance, k, &frame) }
        };
        if let Some(payload) = data.panic.take() {
            resume_unwind(payload);
        }
        match s {
            status::OK => Ok(DeviceFlow::Continue),
            status::FINISH => Ok(DeviceFlow::Finish),
            _ => Err(CallError::from_note(s, &note)),
        }
    }

    /// Checks a frame's buffers against the cells' lengths.
    fn check_cells(what: &str, got: impl ExactSizeIterator<Item = usize>, want: &[usize]) -> Result<(), CallError> {
        if got.len() != want.len() {
            return Err(CallError::frame(format!("{} {what} buffers for {} {what} cells", got.len(), want.len())));
        }
        for (i, (g, w)) in got.zip(want).enumerate() {
            if g < *w {
                return Err(CallError::frame(format!("{what} {i} has {g} bytes, its cell {w}")));
            }
        }
        Ok(())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: abi.md §2 entry 3: the instance came from this module's
        // `create` and is destroyed once, here.
        unsafe { (self.module.destroy)(self.instance) }
    }
}
