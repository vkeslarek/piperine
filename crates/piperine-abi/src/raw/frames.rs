//! The frames, the commit queue and the array view of ABI §8, with the six function types, in the layout of the
//! specification. Nothing calls them yet: they stand beside the present `CallEval` and `CallReact` until the raw
//! layout flips.

use core::ffi::c_void;

use super::{List, RawDeviceType, RawCreated, RawFailureMessage, RawInstance, RawParameterValue};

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
