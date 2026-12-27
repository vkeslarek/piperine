//! The cost of a function call: a `DeviceHandle` computes
//! the buffer lengths of each function once, at `create`, and keeps the pointer lists of a frame
//! between calls, so the second `evaluate` of a function, and the second call of a reaction, allocate nothing, and a buffer shorter than
//! its aspect is still refused with the text it always had. The device type is hand-written with an
//! `evaluate` that does nothing, so a count is the `DeviceHandle`'s own. The allocator is counted per
//! thread, so the other tests' threads never add to a count.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell as StdCell;
use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};
use piperine_abi::thunk::Thunk;
use piperine_abi::layout::F64;
use piperine_abi::raw::{
    List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame, Str, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, TermEnd,
    TermOperator, TermSpecification, Write,
};

thread_local! {
    static ALLOCATIONS: StdCell<usize> = const { StdCell::new(0) };
}

/// The system allocator, counting each allocation of the calling thread.
struct Counting;

// SAFETY: every call is forwarded to `System`, which upholds the `GlobalAlloc` contract; the
// counter is a thread-local `StdCell` that never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The hand-written `gain` device type of this target.
///
/// discrete pins: g=0 (parameter F64); continuous pins: x=0 (port); event pins: e=0 (private); term T0 DIRECT {x, GROUND};
/// fn 0 "out": reads [x, g] writes [T0] partials (0<-0) (0<-1); reaction 0 "sample": on [e] reads [x, g], no commit.
struct Gain;

impl Gain {
    /// The shape of the device type.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = builder.discrete_pin(DiscretePinSpecification::new("g", &F64, Linkage::parameter()));
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground));
        let mut code = FunctionSpecification::new("out");
        let read_x = code.read::<f64>(Read::continuous_pin_value(x));
        let read_g = code.read::<f64>(Read::discrete_pin_value(g));
        let write = code.write::<f64>(Write::term_value(out));
        code.partial(write, read_x);
        code.partial(write, read_g);
        builder.function(code);
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let mut sample = ReactionSpecification::new("sample");
        sample.triggered_by(e);
        sample.read::<f64>(Read::continuous_pin_value(x));
        sample.read::<f64>(Read::discrete_pin_value(g));
        builder.reaction(sample);
        builder.freeze().expect("the gain shape freezes")
    }

    /// The shape every instance of the device type has, built once.
    fn default_shape() -> &'static SharedShape {
        static PROTOTYPE: OnceLock<SharedShape> = OnceLock::new();
        PROTOTYPE.get_or_init(Gain::shape)
    }

    /// `create` of a device type that has nothing but a shape: the instance is a marker no call reads.
    unsafe extern "C" fn create(_device_type: *const RawDeviceType, _values: List<'_, RawParameterValue<'_>>, _message: *mut RawFailureMessage) -> RawCreated {
        RawCreated { status: status::OK, instance: std::ptr::NonNull::<RawInstance>::dangling().as_ptr(), shape: Gain::default_shape().as_raw() }
    }

    /// `destroy` of the marker instance: nothing to free.
    unsafe extern "C" fn destroy(_instance: *mut RawInstance) {}

    /// `evaluate` that does nothing and allocates nothing, so a count is the `DeviceHandle`'s own. The in-tree
    /// device thunk cuts its own frame (generated side, not part of).
    unsafe extern "C" fn evaluate(_instance: *mut RawInstance, _function: u32, _frame: *const RawFunctionFrame) -> u32 {
        status::OK
    }

    /// `react` that does nothing and allocates nothing, so a count is the `DeviceHandle`'s own.
    unsafe extern "C" fn react(_instance: *mut RawInstance, _reaction: u32, _frame: *const RawReactionFrame) -> u32 {
        status::OK
    }

    /// The device type.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| {
            // SAFETY: the default shape is a static shape, and the four entries keep the contracts of
            // ABI §8 for the process: they read nothing and the instance is never dereferenced.
            unsafe {
                RawDeviceType::from_raw_parts(Str::from_static("gain"), Gain::default_shape().as_raw(), std::ptr::null(), Gain::create, Gain::destroy, Gain::evaluate, Gain::react)
            }
        })
    }
}

/// What the tests of this target read of a run.
struct Probe;

impl Probe {
    /// The allocations the calling thread makes while `work` runs.
    fn allocations_during(work: impl FnOnce()) -> usize {
        let before = ALLOCATIONS.with(StdCell::get);
        work();
        ALLOCATIONS.with(StdCell::get) - before
    }
}

#[test]
fn the_second_eval_of_a_function_allocates_nothing() {
    let g = 4.0f64.to_le_bytes();
    let handle = DeviceHandle::create(Gain::device_type(), &[(0, &g)]).expect("create");
    let x = 1.5f64.to_le_bytes();
    let mut out = [0u8; 8];
    let mut jac = [0.0; 2];
    handle.evaluate(0, &[&x, &g], &mut [&mut out], &[1, 0], &mut jac).expect("the first eval");

    let allocations = Probe::allocations_during(|| {
        handle.evaluate(0, &[&x, &g], &mut [&mut out], &[1, 0], &mut jac).expect("the second eval");
    });

    assert_eq!(allocations, 0, "the second eval allocated");
}

#[test]
fn a_buffer_shorter_than_its_aspect_is_refused_with_the_text_it_always_had() {
    let g = 4.0f64.to_le_bytes();
    let handle = DeviceHandle::create(Gain::device_type(), &[(0, &g)]).expect("create");
    let mut out = [0u8; 8];
    let mut jac = [0.0; 2];
    let short = [0u8; 4];

    let shorter = handle.evaluate(0, &[&short, &g], &mut [&mut out], &[1, 1], &mut jac).expect_err("a short read");
    let fewer = handle.evaluate(0, &[&g], &mut [&mut out], &[1, 1], &mut jac).expect_err("a missing read");

    assert_eq!(shorter.message, "read 0 has 4 bytes, its cell 8");
    assert_eq!(fewer.message, "1 read buffers for 2 read cells");
}

#[test]
fn a_reaction_call_reuses_its_pointer_list() {
    let g = 4.0f64.to_le_bytes();
    let mut handle = DeviceHandle::create(Gain::device_type(), &[(0, &g)]).expect("create");
    let x = 1.5f64.to_le_bytes();
    let mut call = handle.reaction_call(0).expect("the reaction exists");
    call.read(0, &x);
    call.read(1, &g);
    assert_eq!(call.run(&mut |_| status::OK), Ok(ReactionOutcome::Continue), "the first call");

    let allocations = Probe::allocations_during(|| {
        let mut call = handle.reaction_call(0).expect("the reaction exists");
        call.read(0, &x);
        call.read(1, &g);
        assert_eq!(call.run(&mut |_| status::OK), Ok(ReactionOutcome::Continue), "the second call");
        assert_eq!(handle.react(0, &[&x, &g], &mut |_| status::OK), Ok(ReactionOutcome::Continue), "a slice call after it");
    });

    assert_eq!(allocations, 0, "a reaction call after the first allocated");
}

/// A device of the authoring surface whose shape has `TERMS` terms, each written by a function of its own.
struct Wide<const TERMS: usize>;

impl<const TERMS: usize> Wide<TERMS> {
    /// The shape of the device type.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)));
        for at in 0..TERMS {
            let out = builder.term(TermSpecification::new(format!("t{at}").leak(), TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground));
            let mut code = FunctionSpecification::new(format!("f{at}").leak());
            code.write::<f64>(Write::term_value(out));
            builder.function(code);
        }
        builder.freeze().expect("the wide shape freezes")
    }

    /// The allocations of the second `create` of the device type, on both sides of the call: what an instance costs
    /// after the first.
    fn allocations_of_an_instance(device_type: &'static RawDeviceType) -> usize {
        let first = DeviceHandle::create(device_type, &[]).expect("create");
        let mut second = None;
        let allocations = Probe::allocations_during(|| second = Some(DeviceHandle::create(device_type, &[]).expect("create")));
        assert!(first.shares_shape_facts(&second.expect("made")), "two instances of the default shape read it once");
        allocations
    }
}

impl DeviceImplementation for Wide<4> {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Wide::<4>::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Wide, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

impl DeviceImplementation for Wide<200> {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Wide::<200>::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Wide, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn an_instance_costs_no_more_allocations_for_a_longer_shape() {
    static NARROW: OnceLock<RawDeviceType> = OnceLock::new();
    static WIDE: OnceLock<RawDeviceType> = OnceLock::new();
    let narrow = Wide::<4>::allocations_of_an_instance(NARROW.get_or_init(|| Thunk::<Wide<4>>::implemented("narrow")));
    let wide = Wide::<200>::allocations_of_an_instance(WIDE.get_or_init(|| Thunk::<Wide<200>>::implemented("wide")));
    assert_eq!(narrow, wide, "an instance of 200 terms allocates what one of 4 does");
}
