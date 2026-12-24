//! The failure message as a device left it (ABI §8.1.4): the caller hands it out whole, whatever the entry answered, and an error made of one that breaks
//! the rule says how. The device is written against the raw contract, for the thunks of the authoring surface never break it.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;

use piperine_abi::caller::{CallError, DeviceHandle, FailureMessageDefect, FailureMessageReading};
use piperine_abi::raw::{
    List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame, Str, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification};

thread_local! {
    /// The status the next entry of `MessageDevice` returns, and the message it leaves.
    static ANSWER: Cell<(u32, RawFailureMessage)> = const { Cell::new((status::OK, RawFailureMessage::EMPTY)) };
}

/// A device type whose entries answer `ANSWER`, one function and one reaction with no read.
struct MessageDevice;

impl MessageDevice {
    /// The shape of the device type and of its instances.
    fn shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| {
            let mut builder = ShapeBuilder::new();
            let event = builder.event_pin(EventPinSpecification::new("event", Linkage::private()));
            builder.function(FunctionSpecification::new("function"));
            let mut reaction = ReactionSpecification::new("reaction");
            reaction.triggered_by(event);
            builder.reaction(reaction);
            builder.freeze().expect("the shape freezes")
        })
    }

    /// Leaves the message of `ANSWER` in `message`, when it has one, and returns its status.
    ///
    /// # Safety
    ///
    /// `message` is the message of a live call.
    unsafe fn answer(message: *mut RawFailureMessage) -> u32 {
        let (returned, left) = ANSWER.with(Cell::get);
        if left.is_written() {
            // SAFETY: the caller of this function passes the message of a live call.
            unsafe { message.write(left) };
        }
        returned
    }

    /// `create`: the instance is a marker.
    unsafe extern "C" fn create(_: *const RawDeviceType, _: List<'_, RawParameterValue<'_>>, message: *mut RawFailureMessage) -> RawCreated {
        // SAFETY: `message` lives for the call (ABI §8.2).
        match unsafe { Self::answer(message) } {
            status::OK => RawCreated { status: status::OK, instance: std::ptr::NonNull::<RawInstance>::dangling().as_ptr(), shape: Self::device_type().default_shape() },
            other => RawCreated::failed(other),
        }
    }

    /// `destroy` of the marker: nothing to free.
    unsafe extern "C" fn destroy(_: *mut RawInstance) {}

    /// `evaluate` of the one function.
    unsafe extern "C" fn evaluate(_: *mut RawInstance, _: u32, frame: *const RawFunctionFrame) -> u32 {
        // SAFETY: the frame and its message live for the call (ABI §8.4).
        unsafe { Self::answer((*frame).message) }
    }

    /// `react` of the one reaction.
    unsafe extern "C" fn react(_: *mut RawInstance, _: u32, frame: *const RawReactionFrame) -> u32 {
        // SAFETY: the frame and its message live for the call (ABI §8.5).
        unsafe { Self::answer((*frame).message) }
    }

    /// The device type.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| {
            // SAFETY: the default shape is a static one; the instance is a marker no entry opens.
            unsafe {
                RawDeviceType::from_raw_parts(
                    Str::from_static("message_device"),
                    Self::shape().raw(),
                    std::ptr::null::<c_void>(),
                    Self::create,
                    Self::destroy,
                    Self::evaluate,
                    Self::react,
                )
            }
        })
    }

    /// An instance, made with no message.
    fn instance() -> DeviceHandle {
        ANSWER.with(|answer| answer.set((status::OK, RawFailureMessage::EMPTY)));
        DeviceHandle::create(MessageDevice::device_type(), &[]).expect("create")
    }

    /// What `create`, the function and the reaction give when each answers `returned` and leaves `message`: whether it was done, or why not, and the message.
    fn answers(returned: u32, message: RawFailureMessage) -> [(Result<(), CallError>, RawFailureMessage); 3] {
        let mut handle = MessageDevice::instance();
        ANSWER.with(|answer| answer.set((returned, message)));
        let (created, of_create) = DeviceHandle::create_with_message(MessageDevice::device_type(), &[]);
        let evaluated = handle.function_call(0).expect("the function").run_with_message(&[], &mut []);
        let (reacted, of_react) = handle.reaction_call(0).expect("the reaction").run_with_message(&mut |_| status::OK);
        [(created.map(drop), of_create), evaluated, (reacted.map(drop), of_react)]
    }

    /// A text of `length` bytes `a`, its `length` field `told`.
    fn message_of(length: usize, told: u32) -> RawFailureMessage {
        RawFailureMessage { length: told, ..RawFailureMessage::of(7, &"a".repeat(length)) }
    }
}

#[test]
fn a_message_that_keeps_the_rule_is_given_as_it_is() {
    let whole = MessageDevice::message_of(248, 248);
    assert_eq!(whole.defect(), None, "248 bytes fit");
    for (answered, message) in MessageDevice::answers(status::FAULT, whole) {
        let error = answered.expect_err("a fault");
        assert_eq!((error.status, error.code, error.message), (status::FAULT, 7, "a".repeat(248)));
        assert_eq!((message.code, message.length, message.bytes()), (7, 248, "a".repeat(248).as_bytes()));
    }
}

#[test]
fn a_length_past_the_text_is_handed_out_and_told_in_the_error() {
    for told in [249, u32::MAX] {
        let over = MessageDevice::message_of(248, told);
        for (answered, message) in MessageDevice::answers(status::FAULT, over) {
            let text = answered.expect_err("a fault").message;
            assert!(text.starts_with(&"a".repeat(248)), "the bytes there are come first: {text}");
            assert!(text.ends_with(&format!("(the message was cut: its `length` is {told}, over the 248 bytes of `text`, ABI §8.1.4)")), "{text}");
            assert_eq!((message.length, message.bytes().len()), (told, 248), "the length is the one the device wrote");
            assert_eq!(message.defect(), Some(FailureMessageDefect::Cut { length: told }));
        }
    }
}

#[test]
fn a_text_that_is_not_utf8_is_handed_out_and_told_in_the_error() {
    let mut left = RawFailureMessage::of(7, "over 1 V");
    left.text[7] = 0xff;
    for (answered, message) in MessageDevice::answers(status::FAULT, left) {
        let text = answered.expect_err("a fault").message;
        assert_eq!(text, "over 1 \u{fffd} (the message is not UTF-8 from byte 7 on, ABI §8.1.4)");
        assert_eq!((message.bytes(), message.defect()), (&b"over 1 \xff"[..], Some(FailureMessageDefect::NotUtf8 { valid: 7 })));
    }
}

#[test]
fn a_message_left_with_ok_is_handed_out_and_changes_no_answer() {
    for (answered, message) in MessageDevice::answers(status::OK, RawFailureMessage::of(7, "done")) {
        assert_eq!(answered, Ok(()));
        assert_eq!((message.code, message.text()), (7, "done".to_string()));
    }
    for (_, message) in MessageDevice::answers(status::OK, RawFailureMessage::EMPTY) {
        assert!(!message.is_written(), "a call that leaves none gives none, whatever the call before it left");
    }
}

#[test]
fn a_call_that_was_not_made_has_no_message() {
    let mut handle = MessageDevice::instance();
    ANSWER.with(|answer| answer.set((status::FAULT, RawFailureMessage::of(7, "no"))));
    let (first, left) = handle.function_call(0).expect("the function").run_with_message(&[], &mut []);
    assert!(first.is_err() && left.is_written());
    let mut call = handle.function_call(0).expect("the function");
    call.read(0, &[]);
    let (refused, message) = call.run_with_message(&[], &mut []);
    assert!(refused.expect_err("it has no read").message.contains("read 0 does not exist"));
    assert!(!message.is_written(), "the message of the call before is not this one's");
}
