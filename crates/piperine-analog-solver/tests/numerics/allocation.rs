//! The cost of an assembly: once an `Assembly` has
//! evaluated a circuit, evaluating it again at another iterate allocates nothing, and stamping a
//! transient stage into a buffer that already holds the stage's shape allocates nothing, in both stages of a step; nor does
//! solving a linear system again with other values at the same positions. The circuit is one instance of a hand-written module with a
//! `FLOW`, a `DDT` and a `DELAY` term whose `evaluate` does nothing, so a count is the assembly's own
//! (the in-tree device thunk cuts its own frame). The allocator is counted per
//! thread, so the other tests' threads never add to a count.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell as StdCell;
use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::layout::F64;
use piperine_abi::raw::{List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame, Str, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification,
    ToleranceSource, Write,
};
use piperine_analog_solver::device::AnalogBinding::{Discrete, Unknown};
use piperine_analog_solver::device::{SolveEnvironment, AnalogInstance, AnalogPlan, Assembly, JumpPosition, DdtStage};
use piperine_analog_solver::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::linear::{Stamp, StampList};
use piperine_analog_solver::netlist::{AnalogNetlist, NodeIdentifier};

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

/// The hand-written module of this target: one term of each operator the transient stage stamps.
///
/// discrete pins: g=0, max=1 (parameter F64); continuous pins: x=0, y=1, z=2 (port);
/// terms: T0 DIRECT {x, GROUND}, T1 TIME_DERIVATIVE {y, GROUND}, T2 DELAY {z, GROUND} bounded by `max`;
/// fn 0 "out": reads [x, y, z, g] writes [T0, T1, T2, T2 delay] partials (0<-0) (1<-1) (2<-2) (0<-3).
struct Terms;

impl Terms {
    /// The shape of the module.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = builder.discrete_pin(DiscretePinSpecification::new("g", &F64, Linkage::parameter()));
        let max = builder.discrete_pin(DiscretePinSpecification::new("max", &F64, Linkage::parameter()));
        let [x, y, z] = [("x", 0), ("y", 1), ("z", 2)].map(|(name, port)| builder.continuous_pin(ContinuousPinSpecification::new(name, Linkage::port(port))));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground));
        let charge = builder.term(TermSpecification::new("charge", TermOperator::TimeDerivative, TermEnd::Pin(y), TermEnd::Ground));
        let late = builder.term(TermSpecification::new("late", TermOperator::Delay, TermEnd::Pin(z), TermEnd::Ground).maximum_delay(ToleranceSource::Pin(max)));
        let mut code = FunctionSpecification::new("out");
        let reads = [Read::continuous_pin_value(x), Read::continuous_pin_value(y), Read::continuous_pin_value(z), Read::discrete_pin_value(g)].map(|read| code.read::<f64>(read));
        let writes = [Write::term_value(out), Write::term_value(charge), Write::term_value(late), Write::term_delay(late)].map(|write| code.write::<f64>(write));
        code.partial(writes[0], reads[0]);
        code.partial(writes[1], reads[1]);
        code.partial(writes[2], reads[2]);
        code.partial(writes[0], reads[3]);
        builder.function(code);
        builder.freeze().expect("the terms shape freezes")
    }

    /// The shape every instance has, built once.
    fn prototype() -> &'static SharedShape {
        static PROTOTYPE: OnceLock<SharedShape> = OnceLock::new();
        PROTOTYPE.get_or_init(Terms::shape)
    }

    /// `create` of a module that has nothing but a shape: the instance is a marker no call reads.
    unsafe extern "C" fn create(_device_type: *const RawDeviceType, _values: List<'_, RawParameterValue<'_>>, _message: *mut RawFailureMessage) -> RawCreated {
        RawCreated { status: status::OK, instance: std::ptr::NonNull::<RawInstance>::dangling().as_ptr(), shape: Terms::prototype().as_raw() }
    }

    /// `destroy` of the marker instance: nothing to free.
    unsafe extern "C" fn destroy(_instance: *mut RawInstance) {}

    /// `evaluate` that does nothing and allocates nothing: every write keeps its zero bytes.
    unsafe extern "C" fn evaluate(_instance: *mut RawInstance, _function: u32, _frame: *const RawFunctionFrame) -> u32 {
        status::OK
    }

    /// `react` of a module with no reactions.
    unsafe extern "C" fn react(_instance: *mut RawInstance, _reaction: u32, _frame: *const RawReactionFrame) -> u32 {
        status::OK
    }

    /// The device type.
    fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        MODULE.get_or_init(|| {
            // SAFETY: the prototype is a static shape, and the four functions keep the contracts of
            // ABI §2.1 for the process: they read nothing and the instance is never dereferenced.
            unsafe { RawDeviceType::from_raw_parts(Str::from_static("terms"), Terms::prototype().as_raw(), std::ptr::null(), Terms::create, Terms::destroy, Terms::evaluate, Terms::react) }
        })
    }

    /// An assembly of one instance of the module on three nodes.
    fn assembly() -> Assembly {
        let mut netlist = AnalogNetlist::new();
        let nodes: Vec<_> = (0..3).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index))).collect();
        let handle = DeviceHandle::create(Terms::module(), &[]).expect("create terms");
        let (continuous_pins, discrete_pins) = (nodes.into_iter().map(Unknown).collect(), vec![Discrete(0), Discrete(1)]);
        let instance = AnalogInstance { path: "terms".into(), handle, continuous_pins, discrete_pins, event_pins: Vec::new() };
        Assembly::new(AnalogPlan::bind(vec![instance], &netlist).expect("bind"))
    }
}

/// What the tests of this target read of a run.
struct Probe;

impl Probe {
    /// The ambient of every evaluation.
    fn ambient() -> SolveEnvironment {
        SolveEnvironment { time: 0.0, frequency: 0.0, is_static: false, equilibrium: false, gmin: 1e-12, source_scale: 1.0 }
    }

    /// The allocations the calling thread makes while `work` runs.
    fn allocations_during(work: impl FnOnce()) -> usize {
        let before = ALLOCATIONS.with(StdCell::get);
        work();
        ALLOCATIONS.with(StdCell::get) - before
    }
}

#[test]
fn the_second_evaluation_at_a_changed_iterate_allocates_nothing() {
    let mut assembly = Terms::assembly();
    assembly.evaluate(&[0.5; 3], Probe::ambient()).expect("the first evaluation");

    let allocations = Probe::allocations_during(|| {
        assembly.evaluate(&[0.75; 3], Probe::ambient()).expect("the second evaluation");
    });

    assert_eq!(allocations, 0, "the second evaluation allocated");
}

#[test]
fn the_second_stamping_of_each_stage_into_a_kept_buffer_allocates_nothing() {
    for phase in [TrBdf2Phase::Trapezoidal, TrBdf2Phase::Bdf2] {
        let mut assembly = Terms::assembly();
        assembly.push_stage(&[0.25; 3], SolveEnvironment { time: 0.0, ..Probe::ambient() }).expect("a row of history");
        let stage = DdtStage { phase, time_step: 1e-6, prev_time_step: 1e-6, jump: JumpPosition::None };
        let ambient = SolveEnvironment { time: 1e-6, ..Probe::ambient() };
        let mut stamps = StampList::default();
        assembly.assemble_tran_into(&[0.5; 3], ambient, stage, &mut stamps).expect("the first stamping");
        let first = stamps.as_slice().len();

        let allocations = Probe::allocations_during(|| {
            assembly.assemble_tran_into(&[0.75; 3], ambient, stage, &mut stamps).expect("the second stamping");
        });

        assert_eq!(allocations, 0, "the second stamping of the {phase:?} stage allocated");
        assert_eq!(stamps.as_slice().len(), first, "the same stage has the same stamps");
        assert!(first >= 4, "the three terms and the parameter's partial stamp: {first}");
    }
}

#[test]
fn the_second_solve_of_a_system_with_other_values_allocates_nothing() {
    // a tridiagonal matrix of order 40, each diagonal in two stamps
    let stamps = |scale: f64| -> Vec<Stamp<usize, f64>> {
        let row = |row: usize| {
            let own = [Stamp::Matrix(row, row, 2.0 * scale), Stamp::Matrix(row, row, 0.5), Stamp::RightHandSide(row, 1.0)];
            own.into_iter().chain((row > 0).then(|| Stamp::Matrix(row, row - 1, -scale))).chain((row < 39).then_some(Stamp::Matrix(row, row + 1, -1.0)))
        };
        (0..40).flat_map(row).collect()
    };
    let symbolic = FaerSymbolicMatrix::new(40, stamps(1.0)).expect("the pattern is regular");
    let (first, second) = (stamps(1.0), stamps(1.1));
    let mut system = FaerSparseLinearSystem::new(40);
    let mut solution = vec![0.0; 40];
    let mut solve = |stamps: &[Stamp<usize, f64>]| {
        system.reset();
        system.apply_stamps_from(stamps);
        system.solve_refined(&symbolic, &mut solution, |_, right, _, left| {
            left.copy_from_slice(right);
            true
        })
    };
    solve(&first).expect("the first solve");

    let allocations = Probe::allocations_during(|| solve(&second).expect("the second solve"));

    assert_eq!(allocations, 0, "the second solve allocated");
}
