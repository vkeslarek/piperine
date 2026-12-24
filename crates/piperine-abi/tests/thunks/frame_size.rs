//! The `size` of a function frame, of a reaction frame and of a commit queue (ABI §8.1.5, §10, §11.2): one that stops before the last field the device
//! reads is answered `FAULT`, and neither the device nor the queue's `commit` is reached. The raw-pointer calls here stand in for an older solver.

use std::cell::Cell;
use std::ffi::c_void;
use std::mem::offset_of;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{List, RawCommitQueue, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawReactionFrame, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, WritePosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Write};
use piperine_device_fixtures::examples::ShapeParts;

thread_local! {
    /// How many times a function or a reaction of `FiringDevice` ran on this thread.
    static ENTERED: Cell<usize> = const { Cell::new(0) };
}

/// A device of one private event pin, which its function fires by a write and its reaction by a commit.
struct FiringDevice;

impl FiringDevice {
    /// The shape of the device type.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let event = builder.event_pin(EventPinSpecification::new("event", Linkage::private()));
        let mut function = FunctionSpecification::new("fire");
        function.write::<u8>(Write::event_pin_fired(event));
        builder.function(function);
        let mut reaction = ReactionSpecification::new("repeat");
        reaction.triggered_by(event);
        reaction.commit_site(CommitSiteSpecification::event_pin(event));
        builder.reaction(reaction);
        builder.freeze().expect("the shape freezes")
    }
}

impl DeviceImplementation for FiringDevice {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FiringDevice::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FiringDevice, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        ENTERED.with(|entered| entered.set(entered.get() + 1));
        frame.write(WritePosition::at(0), &1u8)
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ENTERED.with(|entered| entered.set(entered.get() + 1));
        frame.commit_site(CommitSiteIndex::at(0)).fire(0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// What one call left behind.
#[derive(Debug, PartialEq, Eq)]
struct CallTrace {
    /// The status of the call.
    status: u32,
    /// How many times the code of the device ran.
    entered: usize,
    /// How many times the device's effect was seen: a nonzero write, or a commit that reached the queue.
    effects: usize,
    /// The text of the failure message.
    message: String,
}

impl CallTrace {
    /// A call that ran the device once, with its one effect.
    fn whole() -> CallTrace {
        CallTrace { status: status::OK, entered: 1, effects: 1, message: String::new() }
    }

    /// A call answered `FAULT` with `message`, whose device never ran.
    fn refused(message: &str) -> CallTrace {
        CallTrace { status: status::FAULT, entered: 0, effects: 0, message: message.to_string() }
    }
}

/// One instance of `FiringDevice`, called through its raw entries with frames of a chosen `size`. Every field of a frame is valid whatever its `size`
/// says, so that a device that read past `size` would run and be seen.
struct SizedCalls {
    /// The device type.
    device_type: RawDeviceType,
    /// What `create` answered.
    created: RawCreated,
}

impl SizedCalls {
    /// A new instance.
    fn new() -> SizedCalls {
        let device_type = RawDeviceType::implemented_by::<FiringDevice>("firing");
        let mut message = RawFailureMessage::EMPTY;
        // SAFETY: ABI §8.2: the device type is live, the list is empty and the message lives for the call.
        let created = unsafe { (device_type.create())(&device_type, List::empty(), &mut message) };
        assert_eq!(created.status, status::OK, "{}", Self::text(&message));
        SizedCalls { device_type, created }
    }

    /// The text of `message`.
    fn text(message: &RawFailureMessage) -> String {
        std::str::from_utf8(&message.text[..message.length as usize]).expect("the message is UTF-8").to_string()
    }

    /// The function, called with a frame that says it is `size` bytes long.
    fn evaluate(&self, size: usize) -> CallTrace {
        ENTERED.with(|entered| entered.set(0));
        let mut fired = [0u8; 1];
        let writes = [fired.as_mut_ptr()];
        let mut message = RawFailureMessage::EMPTY;
        let frame = RawFunctionFrame {
            size: size as u32,
            reads: std::ptr::null(),
            writes: writes.as_ptr(),
            wanted: std::ptr::null(),
            partials: std::ptr::null_mut(),
            message: &mut message,
        };
        // SAFETY: ABI §8.4: the function has no read and no partial, and its one write has a buffer of one byte.
        let status = unsafe { (self.device_type.evaluate())(self.created.instance, 0, &frame) };
        CallTrace { status, entered: ENTERED.with(Cell::get), effects: usize::from(fired[0]), message: Self::text(&message) }
    }

    /// The reaction, called with a frame and a commit queue that say they are `frame_size` and `queue_size` bytes long.
    fn react(&self, frame_size: usize, queue_size: usize) -> CallTrace {
        ENTERED.with(|entered| entered.set(0));
        let mut commits = 0usize;
        let queue = RawCommitQueue { size: queue_size as u32, commit: Self::count_commit };
        let mut message = RawFailureMessage::EMPTY;
        let frame = RawReactionFrame {
            size: frame_size as u32,
            reads: std::ptr::null(),
            commit_queue: &queue,
            commit_queue_context: (&raw mut commits).cast::<c_void>(),
            message: &mut message,
        };
        // SAFETY: ABI §8.5: the reaction has no read; the queue and its context outlive the call.
        let status = unsafe { (self.device_type.react())(self.created.instance, 0, &frame) };
        CallTrace { status, entered: ENTERED.with(Cell::get), effects: commits, message: Self::text(&message) }
    }

    /// The `commit` of the queue: counts the call in its context.
    unsafe extern "C" fn count_commit(context: *mut c_void, _: u32, _: u64, _: u32, _: u32, _: *const u8, _: f64) -> u32 {
        // SAFETY: `context` is the counter `react` passed as `commit_queue_context`, which only this call uses.
        unsafe { *context.cast::<usize>() += 1 };
        status::OK
    }
}

impl Drop for SizedCalls {
    fn drop(&mut self) {
        // SAFETY: ABI §8.3: the instance came from `create` and no call on it follows.
        unsafe { (self.device_type.destroy())(self.created.instance) }
    }
}

#[test]
fn a_function_frame_shorter_than_the_device_reads_is_a_fault_with_no_message() {
    // ABI §8.1.5, §10: the frame may not reach `message`, so the status alone says it
    let calls = SizedCalls::new();
    let whole = size_of::<RawFunctionFrame>();
    assert_eq!(calls.evaluate(whole), CallTrace::whole());
    for size in [0, offset_of!(RawFunctionFrame, reads), offset_of!(RawFunctionFrame, message), whole - 1] {
        assert_eq!(calls.evaluate(size), CallTrace::refused(""), "a function frame of {size} bytes");
    }
    assert_eq!(calls.evaluate(whole + 8), CallTrace::whole(), "ABI §11.2: a field a newer solver appended is not read");
}

#[test]
fn a_reaction_frame_shorter_than_the_device_reads_is_a_fault_with_no_message() {
    // ABI §8.1.5, §10
    let calls = SizedCalls::new();
    let (whole, queue) = (size_of::<RawReactionFrame>(), size_of::<RawCommitQueue>());
    assert_eq!(calls.react(whole, queue), CallTrace::whole());
    for size in [0, offset_of!(RawReactionFrame, reads), offset_of!(RawReactionFrame, message), whole - 1] {
        assert_eq!(calls.react(size, queue), CallTrace::refused(""), "a reaction frame of {size} bytes");
    }
    assert_eq!(calls.react(whole + 8, queue), CallTrace::whole(), "ABI §11.2: a field a newer solver appended is not read");
}

#[test]
fn a_commit_queue_that_stops_before_its_commit_entry_is_a_fault_naming_its_size() {
    // ABI §8.1.5, §11.4: the reaction frame reaches `message`, so the fault says what is short, before the reaction runs
    let calls = SizedCalls::new();
    let (frame, whole) = (size_of::<RawReactionFrame>(), size_of::<RawCommitQueue>());
    for size in [0, offset_of!(RawCommitQueue, commit), whole - 1] {
        let message = format!("the commit queue's size {size} does not reach its commit entry");
        assert_eq!(calls.react(frame, size), CallTrace::refused(&message), "a commit queue of {size} bytes");
    }
    assert_eq!(calls.react(frame, whole + 8), CallTrace::whole(), "ABI §11.2: a field a newer solver appended is not read");
}
