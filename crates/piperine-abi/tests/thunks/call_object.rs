//! The call objects of `DeviceHandle` (ABI §8.4, §8.5): a `FunctionCall` or a `ReactionCall`, built a buffer at a
//! time over the buffers the handle reuses, gives what the slice calls `evaluate` and `react` give for every function
//! and reaction of every worked example of ABI Annex E; a buffer of the wrong length, or one never lent, is refused
//! with the text the slice call has.

use std::sync::OnceLock;

use piperine_abi::caller::{BoundFrameId, BoundFrames, CallError, DeviceHandle, RequestedCommit};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::raw::{RawDeviceType, status};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};
use piperine_device_fixtures::circuit::{Capacitor, Resistor};
use piperine_device_fixtures::digital::DataFlipFlop;
use piperine_device_fixtures::examples::{DigitalToAnalog, LimitingDiode, ShapeParts};
use piperine_device_fixtures::mixed_design::Comparator;

static RESISTOR: OnceLock<RawDeviceType> = OnceLock::new();
static DIODE: OnceLock<RawDeviceType> = OnceLock::new();
static CAPACITOR: OnceLock<RawDeviceType> = OnceLock::new();
static FLIP_FLOP: OnceLock<RawDeviceType> = OnceLock::new();
static COMPARATOR: OnceLock<RawDeviceType> = OnceLock::new();
static DAC: OnceLock<RawDeviceType> = OnceLock::new();

/// What a function call gave: its result, each write's bytes, and the partials.
type FunctionResult = (Result<(), CallError>, Vec<Vec<u8>>, Vec<f64>);

/// What a reaction call gave: its result and each commit `(commit site, element, offset, bytes, after)`.
type ReactionResult = (Result<ReactionOutcome, CallError>, Vec<(u32, u64, u32, Vec<u8>, f64)>);

/// The calls the tests of this module make, each through a call object and through the slice call.
struct CallPair;

impl CallPair {
    /// Every worked example of ABI Annex E.
    fn devices() -> [&'static RawDeviceType; 6] {
        [
            ShapeParts::module_of::<Resistor>(&RESISTOR, "Resistor"),
            ShapeParts::module_of::<LimitingDiode>(&DIODE, "Diode"),
            ShapeParts::module_of::<Capacitor>(&CAPACITOR, "Capacitor"),
            ShapeParts::module_of::<DataFlipFlop>(&FLIP_FLOP, "FlipFlop"),
            ShapeParts::module_of::<Comparator>(&COMPARATOR, "Comparator"),
            ShapeParts::module_of::<DigitalToAnalog>(&DAC, "Dac"),
        ]
    }

    /// A read of `length` bytes at `position`: a real for eight bytes, a set bit for one, a pattern otherwise.
    fn read_bytes(position: usize, length: usize) -> Vec<u8> {
        match length {
            8 => (0.25 + 0.125 * position as f64).to_le_bytes().to_vec(),
            1 => vec![1],
            _ => (0..length).map(|at| (at * 37 + position) as u8).collect(),
        }
    }

    /// The reads of a frame of `lengths`.
    fn reads(lengths: &[usize]) -> Vec<Vec<u8>> {
        lengths.iter().enumerate().map(|(position, length)| Self::read_bytes(position, *length)).collect()
    }

    /// The read and write lengths of function `function` of `handle`.
    fn function_lengths(handle: &DeviceHandle, function: u32) -> (Vec<usize>, Vec<usize>) {
        let lengths = handle.frame_lengths().expect("the view reads the shape");
        let index = FunctionIndex::at(function);
        (lengths.read_lengths_of(index).expect("a function").to_vec(), lengths.write_lengths_of(index).expect("a function").to_vec())
    }

    /// Function `function` through `evaluate`, every partial wanted.
    fn by_slice_call(handle: &DeviceHandle, function: u32) -> FunctionResult {
        let (read_lengths, write_lengths) = Self::function_lengths(handle, function);
        let reads = Self::reads(&read_lengths);
        let mut writes: Vec<Vec<u8>> = write_lengths.iter().map(|length| vec![0u8; *length]).collect();
        let partials = handle.shape().functions.get(function as usize).expect("a function").partials.len();
        let mut values = vec![0.0; partials];
        let read_slices: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let mut write_slices: Vec<&mut [u8]> = writes.iter_mut().map(Vec::as_mut_slice).collect();
        let result = handle.evaluate(function, &read_slices, &mut write_slices, &vec![1; partials], &mut values);
        (result, writes, values)
    }

    /// Function `function` through a `FunctionCall`, every partial wanted, the buffers lent last position first.
    fn by_call(handle: &mut DeviceHandle, function: u32) -> FunctionResult {
        let (read_lengths, write_lengths) = Self::function_lengths(handle, function);
        let reads = Self::reads(&read_lengths);
        let mut writes: Vec<Vec<u8>> = write_lengths.iter().map(|length| vec![0u8; *length]).collect();
        let partials = handle.shape().functions.get(function as usize).expect("a function").partials.len();
        let mut values = vec![0.0; partials];
        let wanted = vec![1; partials];
        let mut call = handle.function_call(function).expect("the function exists");
        for (position, read) in reads.iter().enumerate().rev() {
            call.read(position, read);
        }
        for (position, write) in writes.iter_mut().enumerate().rev() {
            call.write(position, write);
        }
        let result = call.run(&wanted, &mut values);
        (result, writes, values)
    }

    /// Function `function` of `handle` through the frame `id` of `frames`, as [`CallPair::by_call`] lends its buffers.
    fn by_bound_call(frames: &mut BoundFrames, handle: &mut DeviceHandle, id: BoundFrameId, function: u32) -> FunctionResult {
        let (read_lengths, write_lengths) = Self::function_lengths(handle, function);
        let reads = Self::reads(&read_lengths);
        let mut writes: Vec<Vec<u8>> = write_lengths.iter().map(|length| vec![0u8; *length]).collect();
        let partials = handle.shape().functions.get(function as usize).expect("a function").partials.len();
        let mut values = vec![0.0; partials];
        let wanted = vec![1; partials];
        let mut call = frames.function_call(handle, id).expect("the frame is bound on this instance");
        for (position, read) in reads.iter().enumerate().rev() {
            call.read(position, read);
        }
        for (position, write) in writes.iter_mut().enumerate().rev() {
            call.write(position, write);
        }
        let result = call.run(&wanted, &mut values);
        (result, writes, values)
    }

    /// Reaction `reaction` of `handle` through the frame `id` of `frames`.
    fn react_by_bound_call(frames: &mut BoundFrames, handle: &mut DeviceHandle, id: BoundFrameId, reaction: u32) -> ReactionResult {
        let lengths = handle.frame_lengths().and_then(|lengths| lengths.reaction_read_lengths_of(ReactionIndex::at(reaction))).expect("a reaction").to_vec();
        let reads = Self::reads(&lengths);
        let mut made = Vec::new();
        let mut call = frames.reaction_call(handle, id).expect("the frame is bound on this instance");
        for (position, read) in reads.iter().enumerate() {
            call.read(position, read);
        }
        let result = call.run(&mut |commit: RequestedCommit<'_>| {
            made.push((commit.commit_site, commit.element, commit.offset, commit.bytes.to_vec(), commit.after));
            status::OK
        });
        (result, made)
    }

    /// Reaction `reaction` of `handle` through `react`.
    fn react_by_slice_call(handle: &mut DeviceHandle, reaction: u32) -> ReactionResult {
        let lengths = handle.frame_lengths().and_then(|lengths| lengths.reaction_read_lengths_of(ReactionIndex::at(reaction))).expect("a reaction").to_vec();
        let reads = Self::reads(&lengths);
        let read_slices: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let mut made = Vec::new();
        let result = handle.react(reaction, &read_slices, &mut |commit: RequestedCommit<'_>| {
            made.push((commit.commit_site, commit.element, commit.offset, commit.bytes.to_vec(), commit.after));
            status::OK
        });
        (result, made)
    }

    /// Reaction `reaction` of `handle` through a `ReactionCall`.
    fn react_by_call(handle: &mut DeviceHandle, reaction: u32) -> ReactionResult {
        let lengths = handle.frame_lengths().and_then(|lengths| lengths.reaction_read_lengths_of(ReactionIndex::at(reaction))).expect("a reaction").to_vec();
        let reads = Self::reads(&lengths);
        let mut made = Vec::new();
        let mut call = handle.reaction_call(reaction).expect("the reaction exists");
        for (position, read) in reads.iter().enumerate() {
            call.read(position, read);
        }
        let result = call.run(&mut |commit: RequestedCommit<'_>| {
            made.push((commit.commit_site, commit.element, commit.offset, commit.bytes.to_vec(), commit.after));
            status::OK
        });
        (result, made)
    }
}

#[test]
fn a_call_object_gives_the_results_of_the_slice_call() {
    for device in CallPair::devices() {
        let name = device.name().as_str();
        let mut handle = DeviceHandle::create(device, &[]).unwrap_or_else(|error| panic!("create {name}: {error}"));
        let (functions, reactions) = (handle.shape().functions.len() as u32, handle.shape().reactions.len() as u32);
        for function in 0..functions {
            let by_slice_call = CallPair::by_slice_call(&handle, function);
            let by_call = CallPair::by_call(&mut handle, function);
            assert!(by_slice_call.0.is_ok(), "{name} fn {function}: {:?}", by_slice_call.0);
            assert_eq!(by_call, by_slice_call, "{name} fn {function}");
        }
        for reaction in 0..reactions {
            let by_slice_call = CallPair::react_by_slice_call(&mut handle, reaction);
            let by_call = CallPair::react_by_call(&mut handle, reaction);
            assert!(by_slice_call.0.is_ok(), "{name} reaction {reaction}: {:?}", by_slice_call.0);
            assert_eq!(by_call, by_slice_call, "{name} reaction {reaction}");
        }
    }
}

#[test]
fn a_buffer_of_the_wrong_length_is_refused_as_before() {
    let [resistor, ..] = CallPair::devices();
    let mut handle = DeviceHandle::create(resistor, &[]).expect("create");
    let (read_lengths, _) = CallPair::function_lengths(&handle, 0);
    assert_eq!(read_lengths, [8, 8, 8], "the resistor's function reads two node voltages and r");
    let real = 1.0f64.to_le_bytes();
    let short = [0u8; 4];
    let mut out = [0u8; 8];
    let mut partials = [0.0; 3];

    let before = handle.evaluate(0, &[&real, &short, &real], &mut [&mut out], &[1; 3], &mut partials).expect_err("a short read");
    let mut call = handle.function_call(0).expect("the function exists");
    call.read(0, &real);
    call.read(1, &short);
    call.read(2, &real);
    call.write(0, &mut out);
    assert_eq!(call.run(&[1; 3], &mut partials).expect_err("a short read"), before);
    assert_eq!(before.message, "read 1 has 4 bytes, its cell 8");

    let before = handle.evaluate(0, &[&real, &real], &mut [&mut out], &[1; 3], &mut partials).expect_err("a missing read");
    let mut call = handle.function_call(0).expect("the function exists");
    call.read(0, &real);
    call.read(2, &real);
    call.write(0, &mut out);
    assert_eq!(call.run(&[1; 3], &mut partials).expect_err("a read never lent"), before);
    assert_eq!(before.message, "2 read buffers for 3 read cells");

    let mut short_out = [0u8; 2];
    let before = handle.evaluate(0, &[&real, &real, &real], &mut [&mut short_out], &[1; 3], &mut partials).expect_err("a short write");
    let mut call = handle.function_call(0).expect("the function exists");
    for position in 0..3 {
        call.read(position, &real);
    }
    call.write(0, &mut short_out);
    assert_eq!(call.run(&[1; 3], &mut partials).expect_err("a short write"), before);

    let mut call = handle.function_call(0).expect("the function exists");
    call.read(3, &real);
    let past = call.run(&[1; 3], &mut partials).expect_err("a read the function does not have");
    assert_eq!((past.status, past.message.as_str()), (status::FAULT, "read 3 does not exist: function 0 has 3 read cells"));
    assert_eq!(handle.function_call(9).err().map(|error| error.message), Some("function 9 does not exist".to_string()));
    assert_eq!(handle.reaction_call(9).err().map(|error| error.message), Some("reaction 9 does not exist".to_string()));
}

#[test]
fn an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant() {
    let [.., flip_flop, _, _] = CallPair::devices();
    let mut handle = DeviceHandle::create(flip_flop, &[]).expect("create");
    for _ in 0..10 {
        let (result, ..) = CallPair::by_call(&mut handle, 0);
        assert!(result.is_ok(), "{result:?}");
        let (result, _) = CallPair::react_by_call(&mut handle, 0);
        assert!(result.is_ok(), "{result:?}");
    }
    assert_eq!(handle.locks_taken(), 0, "an unshared handle took a lock");

    let analog = handle.share();
    for instant in 1..=3 {
        let mut held = handle.hold();
        for _ in 0..4 {
            let (read_lengths, write_lengths) = CallPair::function_lengths(&analog, 0);
            let reads = CallPair::reads(&read_lengths);
            let mut written = vec![0u8; write_lengths[0]];
            let mut call = held.function_call(0).expect("the function exists");
            for (position, read) in reads.iter().enumerate() {
                call.read(position, read);
            }
            call.write(0, &mut written);
            assert_eq!(call.run(&[], &mut []), Ok(()));
            let reaction_reads = CallPair::reads(&[1]);
            let mut call = held.reaction_call(0).expect("the reaction exists");
            call.read(0, &reaction_reads[0]);
            assert!(call.run(&mut |_| status::OK).is_ok());
        }
        drop(held);
        assert_eq!(analog.locks_taken(), instant, "one lock per instant of a shared handle");
    }
    let (result, ..) = CallPair::by_call(&mut handle, 0);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(handle.locks_taken(), 4, "a call of a shared handle outside a hold takes the lock for its length");
}

#[test]
fn a_bound_frame_of_a_share_that_calls_alone_gives_the_results_of_a_call_and_takes_no_lock() {
    let [.., flip_flop, _, _] = CallPair::devices();
    let created = DeviceHandle::create(flip_flop, &[]).expect("create");
    let shape = created.share_shape();
    let mut alone = created.calling_alone();
    let mut reference = DeviceHandle::create(flip_flop, &[]).expect("create");
    let mut frames = BoundFrames::new();
    let function = frames.bind_function(&alone, 0).expect("the function binds");
    let reaction = frames.bind_reaction(&alone, 0).expect("the reaction binds");
    for _ in 0..10 {
        assert_eq!(CallPair::by_bound_call(&mut frames, &mut alone, function, 0), CallPair::by_call(&mut reference, 0));
        assert_eq!(CallPair::react_by_bound_call(&mut frames, &mut alone, reaction, 0), CallPair::react_by_call(&mut reference, 0));
    }
    assert_eq!(alone.locks_taken(), 0, "a share that calls alone took a lock");
    let refusal = Some("a shape share of an instance makes no call".to_string());
    assert_eq!(frames.bind_function(&shape, 0).err().map(|error| error.message), refusal, "a shape share binds no frame");
    assert_eq!(CallPair::by_slice_call(&shape, 0).0.err().map(|error| error.message), refusal, "a shape share makes no call");
    assert_eq!(alone.share().function_call(0).err().map(|error| error.message), refusal, "a share of a share that calls alone is a shape share");
    let elsewhere = frames.function_call(&mut reference, function).err().map(|error| error.message);
    assert_eq!(elsewhere, Some("frame 0 was bound on another instance".to_string()));
    assert_eq!(frames.function_call(&mut alone, reaction).err().map(|error| error.message), Some("frame 1 is not a bound frame of that kind".to_string()));
}

#[test]
fn a_frame_bound_on_a_dropped_instance_is_refused_on_the_next_one() {
    // a frame names its instance, not an address: once the instance is dropped, an instance created where it stood
    // (the allocator hands the freed block back to the next handle of the same size) is another instance
    let [.., flip_flop, _, _] = CallPair::devices();
    let mut frames = BoundFrames::new();
    let dropped = DeviceHandle::create(flip_flop, &[]).expect("create");
    let function = frames.bind_function(&dropped, 0).expect("the function binds");
    let reaction = frames.bind_reaction(&dropped, 0).expect("the reaction binds");
    drop(dropped);
    let refusal = |frame: u32| Some(format!("frame {frame} was bound on another instance"));
    let mut later: Vec<DeviceHandle> = (0..8).map(|_| DeviceHandle::create(flip_flop, &[]).expect("create")).collect();
    for handle in &mut later {
        assert_eq!(frames.function_call(handle, function).err().map(|error| error.message), refusal(0));
        assert_eq!(frames.reaction_call(handle, reaction).err().map(|error| error.message), refusal(1));
    }
}

#[test]
fn a_bound_frame_of_an_instance_another_share_calls_takes_its_lock_for_each_call() {
    let [.., flip_flop, _, _] = CallPair::devices();
    let created = DeviceHandle::create(flip_flop, &[]).expect("create");
    let analog = created.share();
    let mut digital = created.calling_alone();
    let mut frames = BoundFrames::new();
    let function = frames.bind_function(&digital, 0).expect("the function binds");
    for _ in 0..4 {
        let (result, ..) = CallPair::by_bound_call(&mut frames, &mut digital, function, 0);
        assert!(result.is_ok(), "{result:?}");
    }
    assert_eq!(analog.locks_taken(), 4, "a call of an instance two shares call takes its lock");
}
