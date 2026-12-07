//! The frames, the commit queue and the array view of ABI §8, with the six function types, in the layout of the
//! specification: what `evaluate` and `react` receive, and how a reaction commits and reads an array.

use core::ffi::c_void;
use core::mem::size_of;

use super::{List, RawDeviceType, RawCreated, RawFailureMessage, RawInstance, RawParameterValue, aspect};

// listing frames
/// What `evaluate` receives (ABI §8).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawFunctionFrame {
    /// The size of this frame in bytes.
    pub size: u32,
    /// One pointer per read.
    pub reads: *const *const u8,
    /// One pointer per write.
    pub writes: *const *mut u8,
    /// One byte per partial: 1 when the caller wants it.
    pub wanted: *const u8,
    /// One real per partial, zeroed.
    pub partials: *mut f64,
    /// Where a fault leaves its text.
    pub message: *mut RawFailureMessage,
}

/// What `react` receives (ABI §8).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawReactionFrame {
    /// The size of this frame in bytes.
    pub size: u32,
    /// One pointer per read.
    pub reads: *const *const u8,
    /// Where the reaction's commits go.
    pub commit_queue: *const RawCommitQueue,
    /// The context `commit` receives.
    pub commit_queue_context: *mut c_void,
    /// Where a fault leaves its text.
    pub message: *mut RawFailureMessage,
}

/// The reaction's handle on the commit queue (ABI §8, annex C).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawCommitQueue {
    /// The size of this struct in bytes.
    pub size: u32,
    /// Asks for a commit.
    pub commit: CommitFunction,
}
// end listing

/// The elements of an array pin as a read holds them (ABI §8.6).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawArrayView {
    /// The caller's context for `read`.
    pub context: *const c_void,
    /// The number of elements.
    pub element_count: u64,
    /// The size of one element in bytes.
    pub element_size: u32,
    /// Reads one element.
    pub read: ArrayReadFunction,
}

impl RawArrayView {
    /// The view a whole-array read holds in its bytes; `None` when they are too few.
    pub fn from_bytes(bytes: &[u8]) -> Option<RawArrayView> {
        if bytes.len() < size_of::<RawArrayView>() {
            return None;
        }
        // SAFETY: `RawArrayView` is `repr(C)` plain data (pointers, integers); the bytes are enough (checked above)
        // and `read_unaligned` needs no alignment. The caller wrote a real view into this read (ABI §14.1).
        Some(unsafe { core::ptr::read_unaligned(bytes.as_ptr().cast::<RawArrayView>()) })
    }

    /// The bytes of this view, to hand as the bytes of a whole-array read.
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: a `repr(C)` struct is readable as its own `size_of` bytes for the length of the borrow.
        unsafe { core::slice::from_raw_parts((self as *const RawArrayView).cast::<u8>(), size_of::<RawArrayView>()) }
    }

    /// The bytes of `element` for `aspect` (`DISCRETE_PIN_VALUE`, `DISCRETE_PIN_PREVIOUS`, or
    /// `DISCRETE_PIN_CHANGED`, one byte); `None` at or past the element count.
    pub fn element(&self, element: u64, aspect: u32) -> Option<&[u8]> {
        if element >= self.element_count {
            return None;
        }
        let length = if aspect == aspect::DISCRETE_PIN_CHANGED { 1 } else { self.element_size as usize };
        if length == 0 {
            return Some(&[]);
        }
        // SAFETY: ABI §15.6: `read` is the caller's reader for `context` and returns `length` bytes that stay valid
        // and unchanged until the call that holds the view returns, which outlives this borrow of the view.
        Some(unsafe { core::slice::from_raw_parts((self.read)(self.context, element, aspect), length) })
    }
}

/// `create`: builds an instance for the values given.
pub type CreateFunction = for<'a> unsafe extern "C" fn(*const RawDeviceType, List<'a, RawParameterValue<'a>>, *mut RawFailureMessage) -> RawCreated;
/// `destroy`: frees an instance.
pub type DestroyFunction = unsafe extern "C" fn(*mut RawInstance);
/// `evaluate`: runs the function at an index.
pub type EvaluateFunction = unsafe extern "C" fn(*mut RawInstance, u32, *const RawFunctionFrame) -> u32;
/// `react`: runs the reaction at an index.
pub type ReactFunction = unsafe extern "C" fn(*mut RawInstance, u32, *const RawReactionFrame) -> u32;
/// `commit`: asks for a commit through a commit site.
pub type CommitFunction = unsafe extern "C" fn(context: *mut c_void, commit_site: u32, element: u64, offset: u32, length: u32, bytes: *const u8, after: f64) -> u32;
/// `ArrayView.read`: the bytes of one element, for an aspect of a discrete pin.
pub type ArrayReadFunction = unsafe extern "C" fn(context: *const c_void, element: u64, aspect: u32) -> *const u8;
