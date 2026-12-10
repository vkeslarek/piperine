//! The device side of a call (`digital-performance` DP-P3 AC 7): a device type made with `DeviceImplementation`, in
//! this process, called through `DeviceHandle`. Its function writes through the lens with the generated runtime's
//! `Carried::write_pin`, and its reaction makes one commit of one byte through the runtime's `Commits`; once the
//! handle has made a call of each, the thunk, the lens and `Commits` allocate nothing. The allocator of the target
//! counts every allocation of the process.

use std::cell::Cell;
use std::sync::OnceLock;

use piperine_abi::caller::{DeviceHandle, RequestedCommit};
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::BIT;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, Write};
use piperine_heap_fixtures::HeapCounter;
use piperine_transpile::runtime::pin::Carried;
use piperine_transpile::runtime::commits::Commits;

/// The counting allocator of the target.
#[global_allocator]
static HEAP: HeapCounter = HeapCounter::new();

/// An inverter with a register: its function writes `q = !d`, its reaction commits `d` to `r` one nanosecond later.
///
/// discrete pins: d=0 (port BIT), q=1 (port BIT), r=2 (port BIT); event pins: clk=0 (private);
/// fn 0 "invert": reads [d] writes [q]; reaction 0 "register": on [clk] reads [d], commit site S0 on r.
struct Inverter;

impl Inverter {
    /// The shape of the device type.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let d = builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        let r = builder.discrete_pin(DiscretePinSpecification::new("r", &BIT, Linkage::port(2)));
        let clk = builder.event_pin(EventPinSpecification::new("clk", Linkage::private()));
        let mut invert = FunctionSpecification::new("invert");
        invert.read::<u8>(Read::discrete_pin_value(d));
        invert.write::<u8>(Write::discrete_pin_value(q));
        builder.function(invert);
        let mut register = ReactionSpecification::new("register");
        register.triggered_by(clk);
        register.read::<u8>(Read::discrete_pin_value(d));
        register.commit_site(CommitSiteSpecification::discrete_pin(r, 0, 1));
        builder.reaction(register);
        builder.freeze().expect("the shape freezes")
    }

    /// The device type, its entries the thunks of `DeviceImplementation`.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Inverter>("inverter"))
    }
}

impl DeviceImplementation for Inverter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Inverter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Inverter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let d = frame.with_bytes(ReadPosition::at(0), bool::from_pin)?;
        frame.with_write_bytes(WritePosition::at(0), |out| (!d).write_pin(out))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let d = frame.with_bytes(ReadPosition::at(0), bool::from_pin)?;
        let mut commits = Commits::new();
        commits.commit(0, d, 1e-9);
        let outcome = commits.outcome();
        commits.flush(frame)?;
        Ok(outcome)
    }
}

/// The calls the test makes through the handle.
struct InverterCalls;

impl InverterCalls {
    /// Runs the function on `d` and returns `q`.
    fn invert(handle: &mut DeviceHandle, d: u8) -> u8 {
        let read = [d];
        let mut written = [0u8];
        let mut call = handle.function_call(0).expect("the function exists");
        call.read(0, &read);
        call.write(0, &mut written);
        call.run(&[], &mut []).expect("the function runs");
        written[0]
    }

    /// Runs the reaction on `d` and returns the byte it committed, counting its commits in `commits`.
    fn register(handle: &mut DeviceHandle, d: u8, commits: &Cell<u32>) -> u8 {
        let read = [d];
        let committed = Cell::new(u8::MAX);
        let mut call = handle.reaction_call(0).expect("the reaction exists");
        call.read(0, &read);
        let outcome = call.run(&mut |commit: RequestedCommit<'_>| {
            commits.set(commits.get() + 1);
            committed.set(commit.bytes.first().copied().unwrap_or(u8::MAX));
            status::OK
        });
        assert_eq!(outcome, Ok(ReactionOutcome::Continue));
        committed.get()
    }
}

#[test]
fn a_function_and_a_reaction_with_one_small_commit_allocate_nothing() {
    let _alone = HEAP.alone();
    let mut handle = DeviceHandle::create(Inverter::device_type(), &[]).expect("create");
    let commits = Cell::new(0);
    assert_eq!(InverterCalls::invert(&mut handle, 1), 0, "the first call");
    assert_eq!(InverterCalls::register(&mut handle, 1, &commits), 1, "the first reaction");

    let mark = HEAP.mark();
    let (q, r) = (InverterCalls::invert(&mut handle, 0), InverterCalls::register(&mut handle, 0, &commits));
    let allocations = HEAP.allocations_since(mark);

    assert_eq!((q, r, commits.get()), (1, 0, 2), "the calls ran and committed");
    assert_eq!(allocations, 0, "the device side of a call allocated");
}
