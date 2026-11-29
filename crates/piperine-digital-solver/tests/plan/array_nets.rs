//! Array nets (composite-values CV-23 to CV-27, part II §5.1.8, abi.md §3.1 P4a): an array of carriers is one net
//! whose store holds only the elements written, an element never written reads the array's initial value and its
//! `PREVIOUS` is that value, and a rewind restores the map. T67 adds windows and element commits to this target.

use piperine_device_fixtures::solver_devices::array_windows::Poker;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::store::Store;

/// The arrays this target builds: one net of one-byte elements, `count` of them.
struct Arrays;

impl Arrays {
    /// A store holding one array net `lines` of `count` one-byte elements whose initial bytes are `init`.
    fn store(count: u64, init: &[u8]) -> (Store, DigitalNetId) {
        let spec = DigitalNetSpec { initial_value: init.to_vec(), ..DigitalNetSpec::array("lines", 1, 1, count) };
        (Store::new(&[spec]), DigitalNetId(0))
    }
}

#[test]
fn a_sparse_array_stores_only_written_elements_and_rewinds() {
    // CV-27 AC 1, §5.1.8: `1 << 32` elements and 1 000 distinct writes hold 1 000 entries, not 2^32.
    let (mut store, net) = Arrays::store(1 << 32, &[0]);
    for k in 0..1000u64 {
        let element = k * 4_000_000;
        assert!(store.write_element(net, element, 0, &[1]), "element {element} changes from its initial 0");
    }
    assert_eq!(store.array(net).expect("an array net").written_len(), 1000, "storage is what was written");
    assert_eq!(store.element_value(net, 4_000_000), [1]);
    assert_eq!(store.element_value(net, 4_000_001), [0], "a neighbour never written reads the initial value");
    // a write of the value an element already holds is no change and stores nothing
    assert!(!store.write_element(net, 7, 0, &[0]));
    assert_eq!(store.array(net).expect("an array net").written_len(), 1000);

    // R6: a rewind restores the map.
    let mark = store.mark();
    store.begin_microstep();
    assert!(store.write_element(net, 7, 0, &[1]), "a new element");
    assert!(store.write_element(net, 4_000_000, 0, &[0]), "an existing element changes back");
    assert_eq!(store.array(net).expect("an array net").written_len(), 1001);
    store.rewind(&mark);
    assert_eq!(store.array(net).expect("an array net").written_len(), 1000, "the new element left the map");
    assert_eq!(store.element_value(net, 7), [0]);
    assert_eq!(store.element_value(net, 4_000_000), [1], "the changed element has its value back");
    assert_eq!(store.element_previous(net, 4_000_000), [0], "and the previous it had");
    store.release(mark);
}

#[test]
fn an_unwritten_element_reads_its_initial_value_and_previous() {
    // §5.1.8: an element never written reads the array's initial value for that element, and `prev()` is the same.
    // `[x; K]`: one element's bytes for every element.
    let (store, net) = Arrays::store(8, &[5]);
    for element in [0, 3, 7] {
        assert_eq!(store.element_value(net, element), [5], "element {element} of [5; 8]");
        assert_eq!(store.element_previous(net, element), [5], "its previous is the same");
        assert!(!store.element_changed(net, element), "nothing was committed");
    }
    // `[a, b, c]`: every element's bytes.
    let (each, net) = Arrays::store(3, &[1, 2, 3]);
    assert_eq!([0, 1, 2].map(|element| each.element_value(net, element)[0]), [1, 2, 3]);
    // no init: all zero bytes (abi.md §3.1 P3)
    let (zero, net) = Arrays::store(4, &[]);
    assert_eq!(zero.element_value(net, 2), [0]);

    // part IV §13 rule 6: the initial commit is a change of every element, in the microstep it lands in only.
    let (mut store, net) = Arrays::store(8, &[5]);
    store.stamp_initial_array(net);
    store.begin_microstep();
    assert!(store.element_changed(net, 3), "every element changes in the initial microstep");
    assert_eq!(store.array(net).expect("an array net").written_len(), 0, "and none is materialized");
    store.begin_microstep();
    assert!(!store.element_changed(net, 3), "the next microstep it is quiet again");
    // a written element changes in its own microstep and keeps the old value as its previous
    store.begin_microstep();
    assert!(store.write_element(net, 3, 0, &[9]));
    assert!(store.element_changed(net, 3));
    assert!(!store.element_changed(net, 4), "a neighbour did not change");
    assert_eq!((store.element_value(net, 3), store.element_previous(net, 3)), (&[9u8][..], &[5u8][..]));
}

// ─── Windows and element commits (T67) ──────────────────────────────────────

use std::sync::{Arc, OnceLock};

use piperine_abi::caller::Handle;
use piperine_abi::device::{Device, DeviceEval, Fault, DeviceFlow, DeviceReact, DeviceValues};
use piperine_abi::layout::{BIT, BYTE};
use piperine_abi::raw::{ShapeCell, CallModule, RawShape, ShapeStatement, WHOLE, cell, part, role};
use piperine_abi::shape::{ShapeFunctionSpec, PinSpec, ReactionSpec, ShapeBuffer, ShapeRef};
use piperine_abi::thunk::module;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::plan::{DigitalBinding, DigitalPlan, DigitalInstancePlan};
use piperine_digital_solver::tick::{TickResolution, DigitalTick};

/// What the devices and engines of this target share.
struct Kit;

impl Kit {
    /// A statement of one byte on pin `pin`.
    fn statement(pin: u32) -> ShapeStatement {
        ShapeStatement { pin, offset: 0, len: 1, flags: 0, min_after: 0.0 }
    }

    /// An instance of `D` named `path` whose pins are bound as `pins`.
    fn instance<D: Device>(path: &str, library: &'static OnceLock<CallModule>, name: &'static str, pins: Vec<DigitalBinding>) -> DigitalInstancePlan {
        let module = library.get_or_init(|| module::<D>(name));
        DigitalInstancePlan { path: path.to_string(), handle: Handle::create(module, &[]).expect("a fixture device creates"), pins }
    }

    /// An instance named `path` of the compiled `module` whose pins are bound as `pins`.
    fn placed(path: &str, module: &'static CallModule, pins: Vec<DigitalBinding>) -> DigitalInstancePlan {
        DigitalInstancePlan { path: path.to_string(), handle: Handle::create(module, &[]).expect("a fixture device creates"), pins }
    }

    /// An engine over `nets` and `instances`, started.
    fn engine(nets: Vec<DigitalNetSpec>, instances: Vec<DigitalInstancePlan>) -> EngineDigital {
        let plan = DigitalPlan::bind(nets, instances, TickResolution::default()).expect("the fixture plan binds");
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        engine.start().expect("the engine starts");
        engine
    }

    /// Runs the instant at `at` to its end.
    fn instant(engine: &mut EngineDigital, at: DigitalTick) {
        engine.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect("the instant runs");
    }
}

/// On `go`, commits to elements of its array pin `mem` of four elements: element 2 twice in one microstep (`1` then
/// `0`), element 3 once, and elements 1 and 0 each once, `1 ns` later.
struct Banker;
static BANKER_SHAPE: OnceLock<ShapeRef> = OnceLock::new();
static BANKER: OnceLock<CallModule> = OnceLock::new();

impl Device for Banker {
    fn prototype() -> &'static RawShape<'static> {
        BANKER_SHAPE.get_or_init(Banker::shape).shape()
    }
    fn create(_: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault> {
        Ok((Banker, Arc::clone(BANKER_SHAPE.get_or_init(Banker::shape))))
    }
    fn eval(&self, _k: u32, _cx: &mut DeviceEval) -> Result<(), Fault> {
        Ok(())
    }
    fn react(&self, _k: u32, cx: &mut DeviceReact) -> Result<DeviceFlow, Fault> {
        cx.commit_element(0, 2, &[1], 0.0)?;
        cx.commit_element(0, 2, &[0], 0.0)?;
        cx.commit_element(0, 3, &[1], 0.0)?;
        cx.commit_element(0, 1, &[1], 1e-9)?;
        cx.commit_element(0, 0, &[1], 1e-9)?;
        Ok(DeviceFlow::Continue)
    }
}

impl Banker {
    /// pins: `mem` (0, `BIT`, 4 elements), `go` (1, event).
    fn shape() -> ShapeRef {
        let mut buffer = ShapeBuffer::new();
        let mem = buffer.pin(PinSpec { count: 4, ..PinSpec::discrete("mem", role::PORT, &BIT) });
        let go = buffer.pin(PinSpec::event("go", role::PRIVATE));
        buffer.reaction(ReactionSpec { name: "bank", on: vec![go], writes: vec![Kit::statement(mem)], ..ReactionSpec::default() });
        buffer.freeze()
    }
}

/// On `go`, reads its whole array pin `mem` and commits to `sum` how many elements are `1`.
struct Summer;
static SUMMER_SHAPE: OnceLock<ShapeRef> = OnceLock::new();
static SUMMER: OnceLock<CallModule> = OnceLock::new();

impl Device for Summer {
    fn prototype() -> &'static RawShape<'static> {
        SUMMER_SHAPE.get_or_init(Summer::shape).shape()
    }
    fn create(_: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault> {
        Ok((Summer, Arc::clone(SUMMER_SHAPE.get_or_init(Summer::shape))))
    }
    fn eval(&self, _k: u32, _cx: &mut DeviceEval) -> Result<(), Fault> {
        Ok(())
    }
    fn react(&self, _k: u32, cx: &mut DeviceReact) -> Result<DeviceFlow, Fault> {
        let view = cx.array(0);
        let ones = (0..view.count).filter(|element| view.element(*element, part::VALUE) == Some(&[1][..])).count();
        cx.commit(0, &[ones as u8], 0.0)?;
        Ok(DeviceFlow::Continue)
    }
}

impl Summer {
    /// pins: `mem` (0, `BIT`, `count` elements, read whole), `go` (1, event), `sum` (2, `BYTE`).
    fn shape() -> ShapeRef {
        let mut buffer = ShapeBuffer::new();
        let mem = buffer.pin(PinSpec { count: 8, ..PinSpec::discrete("mem", role::PORT, &BIT) });
        let go = buffer.pin(PinSpec::event("go", role::PRIVATE));
        let sum = buffer.pin(PinSpec::discrete("sum", role::PORT, &BYTE));
        buffer.reaction(ReactionSpec {
            name: "sum",
            on: vec![go],
            reads: vec![ShapeCell { kind: cell::PIN, index: mem, part: part::VALUE }],
            elements: vec![WHOLE],
            writes: vec![Kit::statement(sum)],
            ..ReactionSpec::default()
        });
        buffer.freeze()
    }
}

#[test]
fn an_element_window_reads_and_writes_one_element() {
    // CV-23: a scalar pin on one element writes and reads that element only; an array pin on a window reads its run
    // of elements whole. Nets: 0 `lines` (16 elements), 1 `go_poke`, 2 `go_all`, 3 `go_high`, 4 `all`, 5 `high`.
    let nets = vec![
        DigitalNetSpec::array("lines", 1, 1, 16),
        DigitalNetSpec::event("go_poke"),
        DigitalNetSpec::event("go_all"),
        DigitalNetSpec::event("go_high"),
        DigitalNetSpec::discrete("all", 1, 1),
        DigitalNetSpec::discrete("high", 1, 1),
    ];
    let lines = DigitalNetId(0);
    let instances = vec![
        Kit::placed("poker", Poker::module(), vec![DigitalBinding::ArrayElement { net: lines, element: 5 }, DigitalBinding::Net(DigitalNetId(1))]),
        // `Summer` declares 8 elements: `all` sums elements 0..8 of the net, `high` elements 6..14
        Kit::instance::<Summer>("all", &SUMMER, "summer", vec![DigitalBinding::ArrayWindow { net: lines, first: 0, length: 8 }, DigitalBinding::Net(DigitalNetId(2)), DigitalBinding::Net(DigitalNetId(4))]),
        Kit::instance::<Summer>("high", &SUMMER, "summer", vec![DigitalBinding::ArrayWindow { net: lines, first: 6, length: 8 }, DigitalBinding::Net(DigitalNetId(3)), DigitalBinding::Net(DigitalNetId(5))]),
    ];
    let mut engine = Kit::engine(nets, instances);
    Kit::instant(&mut engine, DigitalTick(0));
    assert_eq!(engine.read_element(lines, 5), [0], "element 5 starts at its initial value");
    engine.fire(DigitalNetId(1), DigitalTick(1)).expect("go_poke is an event net");
    Kit::instant(&mut engine, DigitalTick(1));
    for element in 0..16u64 {
        let expected = u8::from(element == 5);
        assert_eq!(engine.read_element(lines, element), [expected], "only element 5 was written (element {element})");
    }
    engine.fire(DigitalNetId(2), DigitalTick(2)).expect("go_all is an event net");
    Kit::instant(&mut engine, DigitalTick(2));
    assert_eq!(engine.read(DigitalNetId(4)), [1], "the whole-array read of window 0..8 saw exactly one element at 1");
    engine.fire(DigitalNetId(3), DigitalTick(2)).expect("go_high is an event net");
    Kit::instant(&mut engine, DigitalTick(2));
    assert_eq!(engine.read(DigitalNetId(5)), [0], "window 6..14 does not hold element 5");
    // a host commit to another element is seen by the next whole read
    engine.host_commit_element(lines, 0, 0, &[1], DigitalTick(3)).expect("element 0 is below the count");
    engine.fire(DigitalNetId(2), DigitalTick(3)).expect("go_all");
    Kit::instant(&mut engine, DigitalTick(3));
    assert_eq!(engine.read(DigitalNetId(4)), [2], "the whole-array read follows the elements");
    assert!(engine.host_commit_element(lines, 16, 0, &[1], DigitalTick(4)).is_err(), "element 16 of 16 is past the end");
    engine.host_commit_element(lines, 6, 0, &[1], DigitalTick(4)).expect("element 6");
    engine.fire(DigitalNetId(3), DigitalTick(4)).expect("go_high");
    Kit::instant(&mut engine, DigitalTick(4));
    assert_eq!(engine.read(DigitalNetId(5)), [1], "element 6 is element 0 of window 6..14");
}

#[test]
fn element_commits_keep_the_last_write_per_level_and_transport_per_element() {
    // abi.md §6 C2 per element: two commits of one microstep to element 2 keep the last; C3 per element: a commit
    // to element 0 does not remove the pending commit of the same statement to element 1.
    let nets = vec![DigitalNetSpec::array("mem", 1, 1, 4), DigitalNetSpec::event("go")];
    let mem = DigitalNetId(0);
    let instances = vec![Kit::instance::<Banker>("bank", &BANKER, "banker", vec![DigitalBinding::Net(mem), DigitalBinding::Net(DigitalNetId(1))])];
    let mut engine = Kit::engine(nets, instances);
    Kit::instant(&mut engine, DigitalTick(0));
    engine.fire(DigitalNetId(1), DigitalTick(1)).expect("go is an event net");
    engine.drain_observations();
    Kit::instant(&mut engine, DigitalTick(1));
    assert_eq!(engine.read_element(mem, 2), [0], "C2: the last write to element 2 wins");
    assert_eq!(engine.read_element(mem, 3), [1], "element 3 was committed once");
    let changed: Vec<String> = engine
        .drain_observations()
        .into_iter()
        .filter_map(|o| match o {
            ObserveObservation::Change { net, .. } => Some(net),
            _ => None,
        })
        .collect();
    assert!(changed.contains(&"mem[3]".to_string()) && !changed.contains(&"mem[2]".to_string()), "element 2 never changed: {changed:?}");
    // 1 ns later, at resolution 1 fs: both delayed commits apply, none transported away by the other
    let due = engine.next_due().expect("the delayed commits are queued");
    Kit::instant(&mut engine, due);
    assert_eq!([engine.read_element(mem, 0)[0], engine.read_element(mem, 1)[0]], [1, 1], "C3 per element");
}

/// Always writes `1` to its scalar pin `bit`: a function, so bound to one element of an array net it is that element's writer.
struct Holder;
static HOLDER_SHAPE: OnceLock<ShapeRef> = OnceLock::new();
static HOLDER: OnceLock<CallModule> = OnceLock::new();

impl Device for Holder {
    fn prototype() -> &'static RawShape<'static> {
        HOLDER_SHAPE.get_or_init(Holder::shape).shape()
    }
    fn create(_: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault> {
        Ok((Holder, Arc::clone(HOLDER_SHAPE.get_or_init(Holder::shape))))
    }
    fn eval(&self, _k: u32, cx: &mut DeviceEval) -> Result<(), Fault> {
        cx.out_bytes(0).copy_from_slice(&[1]);
        Ok(())
    }
    fn react(&self, _k: u32, _cx: &mut DeviceReact) -> Result<DeviceFlow, Fault> {
        Ok(DeviceFlow::Continue)
    }
}

impl Holder {
    /// pins: `bit` (0, `BIT`); function 0 writes it.
    fn shape() -> ShapeRef {
        let mut buffer = ShapeBuffer::new();
        let bit = buffer.pin(PinSpec::discrete("bit", role::PORT, &BIT));
        buffer.function(ShapeFunctionSpec { name: "hold", writes: vec![ShapeCell { kind: cell::PIN, index: bit, part: part::VALUE }], ..ShapeFunctionSpec::default() });
        buffer.freeze()
    }
}

#[test]
fn a_reaction_committing_an_element_a_function_writes_is_a_fault() {
    // P1 per element (abi.md §3.1): a function whose pin is the window of element `held` and a reaction committing
    // elements 0 to 3 of the same array net. The bind rules cannot tell which element a statement names, so the
    // engine faults the commit that lands in the function's window instead of letting the later write win.
    let build = |held: u64| {
        let nets = vec![DigitalNetSpec::array("lines", 1, 1, 8), DigitalNetSpec::event("go")];
        let instances = vec![
            Kit::instance::<Holder>("holder", &HOLDER, "holder", vec![DigitalBinding::ArrayElement { net: DigitalNetId(0), element: held }]),
            Kit::instance::<Banker>("bank", &BANKER, "banker", vec![DigitalBinding::ArrayWindow { net: DigitalNetId(0), first: 0, length: 4 }, DigitalBinding::Net(DigitalNetId(1))]),
        ];
        let plan = DigitalPlan::bind(nets, instances, TickResolution::default()).expect("the pair binds: no static rule proves the element");
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        engine.start().expect("the engine starts");
        Kit::instant(&mut engine, DigitalTick(0));
        engine.fire(DigitalNetId(1), DigitalTick(1)).expect("go is an event net");
        engine
    };
    // control: the function holds element 6, outside what the reaction commits, so the run goes through
    let mut apart = build(6);
    Kit::instant(&mut apart, DigitalTick(1));
    assert_eq!(apart.read_element(DigitalNetId(0), 6), [1], "the function's element holds 1");
    assert_eq!(apart.read_element(DigitalNetId(0), 3), [1], "and the reaction's commits landed");
    // the function holds element 2, which the reaction commits: a fault naming the net and the element
    let mut clash = build(2);
    let fault = clash.run_instant(DigitalTick(1), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect_err("a second writer of element 2");
    let text = fault.to_string();
    assert!(text.contains("element 2") && text.contains("`lines`") && text.contains("P1"), "{text}");
}
