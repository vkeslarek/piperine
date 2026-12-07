//! Array nets (part II §5.1.8, ABI §3.1 P4a): an array of carriers is one net
//! whose store holds only the elements written, an element never written reads the array's initial value and its
//! `PREVIOUS` is that value, and a rewind restores the map. Windows and element commits join this target later.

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
    // no init: all zero bytes (ABI §3.1 P3)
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

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, aspect};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{DigitalBinding, DigitalPlan, DigitalInstancePlan};
use piperine_digital_solver::tick::{TickResolution, DigitalTick};

/// What the devices and engines of this target share.
struct Kit;

impl Kit {
    /// An instance of `D` named `path` whose discrete and event pins are bound as `discrete` and `event`, by row; it has no
    /// continuous pin.
    fn instance<D: DeviceImplementation>(path: &str, library: &'static OnceLock<RawDeviceType>, name: &'static str, discrete: Vec<DigitalBinding>, event: Vec<DigitalBinding>) -> DigitalInstancePlan {
        Kit::placed(path, ShapeParts::module_of::<D>(library, name), discrete, event)
    }

    /// An instance named `path` of the compiled `module` whose discrete and event pins are bound as `discrete` and `event`,
    /// by row; it has no continuous pin.
    fn placed(path: &str, module: &'static RawDeviceType, discrete: Vec<DigitalBinding>, event: Vec<DigitalBinding>) -> DigitalInstancePlan {
        let pins = PinTables { continuous: Vec::new(), discrete, event };
        DigitalInstancePlan { path: path.to_string(), handle: DeviceHandle::create(module, &[]).expect("a fixture device creates"), pins }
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
static BANKER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Banker {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Banker::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Banker, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).element(2).commit(&1u8, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(0)).element(2).commit(&0u8, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(0)).element(3).commit(&1u8, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(0)).element(1).commit(&1u8, 1e-9)?;
        frame.commit_site(CommitSiteIndex::at(0)).element(0).commit(&1u8, 1e-9)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl Banker {
    /// pins: `mem` (0, `BIT`, 4 elements), `go` (1, event).
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mem = builder.discrete_pin(DiscretePinSpecification::new("mem", &BIT, Linkage::port(0)).element_count(4));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let mut bank = ReactionSpecification::new("bank");
        bank.triggered_by(go);
        bank.commit_site(CommitSiteSpecification::discrete_pin(mem, 0, 1));
        builder.reaction(bank);
        builder.freeze().expect("the banker freezes")
    }
}

/// On `go`, reads its whole array pin `mem` and commits to `sum` how many elements are `1`.
struct Summer;
static SUMMER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Summer {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Summer::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Summer, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let view = frame.array(ReadPosition::at(0))?;
        let ones = (0..view.element_count).filter(|element| view.element(*element, aspect::DISCRETE_PIN_VALUE) == Some(&[1][..])).count();
        frame.commit_site(CommitSiteIndex::at(0)).commit(&(ones as u8), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl Summer {
    /// pins: `mem` (0, `BIT`, `count` elements, read whole), `go` (1, event), `sum` (2, `BYTE`).
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mem = builder.discrete_pin(DiscretePinSpecification::new("mem", &BIT, Linkage::port(0)).element_count(8));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let sum = builder.discrete_pin(DiscretePinSpecification::new("sum", &BYTE, Linkage::port(1)));
        let mut total = ReactionSpecification::new("sum");
        total.triggered_by(go);
        total.read_array(Read::discrete_pin_value(mem));
        total.commit_site(CommitSiteSpecification::discrete_pin(sum, 0, 1));
        builder.reaction(total);
        builder.freeze().expect("the summer freezes")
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
        Kit::placed("poker", Poker::module(), vec![DigitalBinding::ArrayElement { net: lines, element: 5 }], vec![DigitalBinding::Net(DigitalNetId(1))]),
        // `Summer` declares 8 elements: `all` sums elements 0..8 of the net, `high` elements 6..14
        Kit::instance::<Summer>("all", &SUMMER, "summer", vec![DigitalBinding::ArrayWindow { net: lines, first: 0, length: 8 }, DigitalBinding::Net(DigitalNetId(4))], vec![DigitalBinding::Net(DigitalNetId(2))]),
        Kit::instance::<Summer>("high", &SUMMER, "summer", vec![DigitalBinding::ArrayWindow { net: lines, first: 6, length: 8 }, DigitalBinding::Net(DigitalNetId(5))], vec![DigitalBinding::Net(DigitalNetId(3))]),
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
    // ABI §6 C2 per element: two commits of one microstep to element 2 keep the last; C3 per element: a commit
    // to element 0 does not remove the pending commit of the same statement to element 1.
    let nets = vec![DigitalNetSpec::array("mem", 1, 1, 4), DigitalNetSpec::event("go")];
    let mem = DigitalNetId(0);
    let instances = vec![Kit::instance::<Banker>("bank", &BANKER, "banker", vec![DigitalBinding::Net(mem)], vec![DigitalBinding::Net(DigitalNetId(1))])];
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

/// On `go`, one reaction commits through three sites with the one `commit` entry: a value (`bit`), an element of an
/// array (`mem[2]`) and an event (`done`).
struct Trio;
static TRIO: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Trio {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Trio::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Trio, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&1u8, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(1)).element(2).commit(&1u8, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(2)).fire(0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl Trio {
    /// pins: `bit` (0, `BIT`), `mem` (1, `BIT`, 4 elements), `done` (2, event), `go` (private event).
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let bit = builder.discrete_pin(DiscretePinSpecification::new("bit", &BIT, Linkage::port(0)));
        let mem = builder.discrete_pin(DiscretePinSpecification::new("mem", &BIT, Linkage::port(1)).element_count(4));
        let done = builder.event_pin(EventPinSpecification::new("done", Linkage::port(2)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let mut all = ReactionSpecification::new("all");
        all.triggered_by(go);
        all.commit_site(CommitSiteSpecification::discrete_pin(bit, 0, 1));
        all.commit_site(CommitSiteSpecification::discrete_pin(mem, 0, 1));
        all.commit_site(CommitSiteSpecification::event_pin(done));
        builder.reaction(all);
        builder.freeze().expect("the trio freezes")
    }
}

#[test]
fn one_commit_entry_serves_a_value_an_element_and_an_event() {
    // ABI §8.6: `commit` is the one entry; the element is 0 for a single value and an event, below the count for an array.
    let nets = vec![DigitalNetSpec::discrete("bit", 1, 1), DigitalNetSpec::array("mem", 1, 1, 4), DigitalNetSpec::event("done"), DigitalNetSpec::event("go")];
    let (bit, mem) = (DigitalNetId(0), DigitalNetId(1));
    let discrete = vec![DigitalBinding::Net(bit), DigitalBinding::Net(mem)];
    let events = vec![DigitalBinding::Net(DigitalNetId(2)), DigitalBinding::Net(DigitalNetId(3))];
    let mut engine = Kit::engine(nets, vec![Kit::instance::<Trio>("trio", &TRIO, "trio", discrete, events)]);
    Kit::instant(&mut engine, DigitalTick(0));
    engine.fire(DigitalNetId(3), DigitalTick(1)).expect("go is an event net");
    engine.drain_observations();
    Kit::instant(&mut engine, DigitalTick(1));
    assert_eq!(engine.read(bit), [1], "the value site committed the value");
    assert_eq!(engine.read_element(mem, 2), [1], "the element site committed element 2");
    for element in [0, 1, 3] {
        assert_eq!(engine.read_element(mem, element), [0], "no other element changed (element {element})");
    }
    let fired: Vec<String> = engine
        .drain_observations()
        .into_iter()
        .filter_map(|observation| match observation {
            ObserveObservation::Fire { net, .. } => Some(net),
            _ => None,
        })
        .collect();
    assert!(fired.contains(&"done".to_string()), "the event site fired its net: {fired:?}");
}

/// Always writes `1` to its scalar pin `bit`: a function, so bound to one element of an array net it is that element's writer.
struct Holder;
static HOLDER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Holder {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Holder::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Holder, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.write(WritePosition::at(0), &1u8)
    }
}

impl Holder {
    /// pins: `bit` (0, `BIT`); function 0 writes it.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let bit = builder.discrete_pin(DiscretePinSpecification::new("bit", &BIT, Linkage::port(0)));
        let mut hold = FunctionSpecification::new("hold");
        hold.write::<u8>(Write::discrete_pin_value(bit));
        builder.function(hold);
        builder.freeze().expect("the holder freezes")
    }
}

#[test]
fn a_reaction_committing_an_element_a_function_writes_is_a_fault() {
    // P1 per element (ABI §3.1): a function whose pin is the window of element `held` and a reaction committing
    // elements 0 to 3 of the same array net. The bind rules cannot tell which element a statement names, so the
    // engine faults the commit that lands in the function's window instead of letting the later write win.
    let build = |held: u64| {
        let nets = vec![DigitalNetSpec::array("lines", 1, 1, 8), DigitalNetSpec::event("go")];
        let instances = vec![
            Kit::instance::<Holder>("holder", &HOLDER, "holder", vec![DigitalBinding::ArrayElement { net: DigitalNetId(0), element: held }], vec![]),
            Kit::instance::<Banker>("bank", &BANKER, "banker", vec![DigitalBinding::ArrayWindow { net: DigitalNetId(0), first: 0, length: 4 }], vec![DigitalBinding::Net(DigitalNetId(1))]),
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
