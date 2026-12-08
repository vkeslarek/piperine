//! The plan of a function call (design §6.4): taken from the shapes once, at bind; a function reads the store's bytes
//! as they were before its call, even those of the net it writes; and a call grows no buffer of the engine.

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, Write};
use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::digital::Inverter;
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::observe::ObservationBuffer;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::run::{DirtyOrder, FunctionRun, InstantEnvironment};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The value field of a drive.
const VALUE: Str = Str::from_static("v");
/// The presence field of a drive (ABI §9.1).
const DRIVING: Str = Str::from_static("driving");
static DRIVE_FIELDS: [ShapeField; 2] = [
    ShapeField { name: VALUE, leaf: leaf::BOOL, offset: 0, count: 1 },
    ShapeField { name: DRIVING, leaf: leaf::BOOL, offset: 1, count: 1 },
];
/// A drive net's layout: a `BIT`'s value, then `driving`.
static DRIVE: ShapeLayout = ShapeLayout { size: 2, align: 1, fields: List::from_slice(&DRIVE_FIELDS) };

thread_local! {
    /// What each call of a `SelfReader` of this thread read, in call order.
    static SEEN: RefCell<Vec<[u8; 2]>> = const { RefCell::new(Vec::new()) };
}

/// A function that writes the drive `[9, 1]` to its own `RELAX` net first, then reads that net and notes what it read.
///
/// pins: y=0 (PORT DRIVE, RELAX).  fn 0 "rewrite": reads [y] writes [y]
struct SelfReader;
static SELF_READER_SHAPE: OnceLock<SharedShape> = OnceLock::new();
static SELF_READER: OnceLock<RawDeviceType> = OnceLock::new();

impl SelfReader {
    /// The shape every `SelfReader` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &DRIVE, Linkage::port(0)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let mut code = FunctionSpecification::new("rewrite");
        code.read_bytes(Read::discrete_pin_value(y), 2);
        code.write_bytes(Write::discrete_pin_value(y), 2);
        builder.function(code);
        builder.freeze().expect("the self reader freezes")
    }

    /// A live instance.
    fn handle() -> DeviceHandle {
        DeviceHandle::create(ShapeParts::module_of::<SelfReader>(&SELF_READER, "self_reader"), &[]).expect("a stub creates")
    }

    /// What the calls of this thread read, in order.
    fn seen() -> Vec<[u8; 2]> {
        SEEN.with(|seen| seen.borrow().clone())
    }
}

impl DeviceImplementation for SelfReader {
    fn default_shape() -> &'static SharedShape {
        ShapeParts::shape_of(&SELF_READER_SHAPE, SelfReader::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SelfReader, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.with_write_bytes(WritePosition::at(0), |bytes| bytes.copy_from_slice(&[9, 1]))?;
        let read = frame.with_bytes(ReadPosition::at(0), |bytes| [bytes[0], bytes[1]])?;
        SEEN.with(|seen| seen.borrow_mut().push(read));
        Ok(())
    }
}

/// A plan with what `FunctionRun` needs, run one microstep after another.
struct CallEnvironment {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtyOrder,
    observation: ObservationBuffer,
    step: u32,
}

impl CallEnvironment {
    /// The environment of `plan`, every function dirty.
    fn new(plan: DigitalPlan) -> CallEnvironment {
        let store = Store::new(&plan.nets);
        let dirty = DirtyOrder::all(&plan);
        CallEnvironment { plan, store, dirty, observation: ObservationBuffer::new(), step: 0 }
    }

    /// One microstep: the host writes `bytes` to the net `name`, and the functions run.
    fn microstep(&mut self, name: &str, bytes: &[u8]) {
        let net = PlanBinding::net_named(&self.plan, name);
        let at = (DigitalTick(5), self.step);
        let ambient = InstantEnvironment::at(DigitalTick(5), 1e-15);
        let mut run = FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation);
        run.write_net(net, 0, bytes, at);
        run.run(at, &ambient).expect("the functions run");
        self.observation.flush();
        self.store.begin_microstep();
        self.step += 1;
    }

    /// The bytes of the net `name`.
    fn value(&self, name: &str) -> Vec<u8> {
        self.store.value(PlanBinding::net_named(&self.plan, name)).to_vec()
    }
}

/// The plans these tests bind.
struct CallDesigns;

impl CallDesigns {
    /// Two inverters in a chain, `a -> m -> z`.
    fn chain() -> DigitalPlan {
        PlanBinding::bind_by_name(
            vec![("first", Inverter::handle(), vec![("a", "a"), ("y", "m")]), ("second", Inverter::handle(), vec![("a", "m"), ("y", "z")])],
            TickResolution::default(),
        )
        .expect("the chain binds")
    }
}

#[test]
fn the_call_plan_is_built_once_at_bind() {
    let mut environment = CallEnvironment::new(CallDesigns::chain());
    let at_bind = environment.plan.shape_readings();
    assert_eq!(at_bind, 2, "one reading per function, taken at bind");
    for step in 0..100 {
        environment.microstep("a", if step % 2 == 0 { &HIGH } else { &LOW });
    }
    assert_eq!(environment.value("z"), LOW, "the chain ran: a low in, z low out after two inversions");
    assert_eq!(environment.plan.shape_readings(), at_bind, "a run takes no reading of a shape");
}

#[test]
fn a_function_that_reads_the_net_it_writes_reads_the_value_before_the_call() {
    // a cycle of one function through its own RELAX net: the first pass reads the absent drive the cycle starts from,
    // the second the drive the first wrote, never the bytes the call itself is writing
    let plan = PlanBinding::bind_by_name(vec![("keep", SelfReader::handle(), vec![("y", "y")])], TickResolution::default()).expect("the loop binds");
    let mut environment = CallEnvironment::new(plan);
    let ambient = InstantEnvironment::at(DigitalTick(5), 1e-15);
    FunctionRun::new(&environment.plan, &mut environment.store, &mut environment.dirty, &mut environment.observation)
        .run((DigitalTick(5), 0), &ambient)
        .expect("the cycle settles");
    assert_eq!(SelfReader::seen(), [[0, 0], [9, 1]]);
    assert_eq!(environment.value("y"), [9, 1]);
}

#[test]
fn a_function_call_allocates_nothing() {
    let mut environment = CallEnvironment::new(CallDesigns::chain());
    environment.microstep("a", &HIGH);
    let warm = environment.plan.call_scratch_capacity();
    assert!(warm > 0, "the scratch holds the buffers of a call");
    for step in 0..1_000 {
        environment.microstep("a", if step % 2 == 0 { &LOW } else { &HIGH });
    }
    assert_eq!(environment.value("m"), LOW, "the last write was high: m is its inverse");
    assert_eq!(environment.plan.call_scratch_capacity(), warm, "no call grew the scratch");
}
