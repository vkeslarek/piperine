//! The bind refusals of the digital crate (ABI §9, §10): a dependency loop through an event net, the one `commit` entry
//! a reaction serves a value, an element of an array and an event through, and a `RESHAPE` answered outside the
//! parameter cone or off the shadow store.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, ReactionSpecification};
use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::digital::{BitFaulty, CheckedParameter, Inverter};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::dag::Dag;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{DigitalBinding, DigitalInstancePlan, DigitalPlan, FnNode};
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The engines and functions these refusals are tried on.
struct Refusals;

impl Refusals {
    /// A function reading and writing the nets `reads` and `writes` whole.
    fn function(name: &str, instance: u32, reads: &[u32], writes: &[u32]) -> FnNode {
        FnNode::over_whole_nets(name, instance, 0, reads.iter().map(|net| DigitalNetId(*net)).collect(), writes.iter().map(|net| DigitalNetId(*net)).collect())
    }

    /// An engine over `nets` and the instance `path` of the module `module`, its discrete and event pins bound as given.
    fn engine(nets: Vec<DigitalNetSpec>, path: &str, module: &'static RawDeviceType, discrete: Vec<DigitalBinding>, event: Vec<DigitalBinding>) -> EngineDigital {
        let pins = PinTables { continuous: Vec::new(), discrete, event };
        let handle = DeviceHandle::create(module, &[]).expect("a fixture device creates");
        let plan = DigitalPlan::bind(nets, vec![DigitalInstancePlan { path: path.to_string(), handle, pins }], TickResolution::default()).expect("the plan binds");
        EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default())
    }

    /// Runs the instant at `at` to its end.
    fn instant(engine: &mut EngineDigital, at: DigitalTick) -> Result<(), DigitalError> {
        engine.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).map(|_| ())
    }

    /// The fault of the first instant of the devices `placed` by name, after `adjust` wrote to the started engine; it must fail.
    fn first_fault(placed: Vec<(&str, DeviceHandle, Vec<(&str, &str)>)>, adjust: impl FnOnce(&mut EngineDigital)) -> DigitalError {
        let plan = PlanBinding::bind_by_name(placed, TickResolution::default()).expect("the plan binds");
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        engine.start().expect("the engine starts");
        adjust(&mut engine);
        Self::instant(&mut engine, DigitalTick(0)).expect_err("the first instant fails")
    }
}

#[test]
fn a_loop_through_an_event_net_is_refused() {
    // ABI §9.1, refusal 2: a loop is legal only through nets flagged RELAXED_LOOP_ALLOWED, and an event net has no flag.
    // Net 0 is a discrete net, net 1 an event net: `fire` writes the event that `answer` reads.
    let mut nets = vec![DigitalNetSpec::discrete("n0", 1, 1), DigitalNetSpec::event("e")];
    let looped = vec![Refusals::function("fire", 0, &[0], &[1]), Refusals::function("answer", 1, &[1], &[0])];
    match Dag::build(&looped, &nets) {
        Err(DigitalError::Bind { rule, what }) => {
            let text = what.join(" ");
            assert_eq!(rule, "event loop");
            assert!(text.contains("fire") && text.contains("answer") && text.contains("`e`"), "{text}");
        }
        other => panic!("expected the event loop to be refused, got {other:?}"),
    }
    // flagging the discrete net of the loop RELAX does not make the loop legal: it still passes through the event net
    nets[0].relax = true;
    match Dag::build(&looped, &nets) {
        Err(DigitalError::Bind { rule, .. }) => assert_eq!(rule, "event loop"),
        other => panic!("a relax net beside the event net is no way out, got {other:?}"),
    }
    // a chain through an event net, with no loop, is legal
    let chain = vec![Refusals::function("fire", 0, &[0], &[1]), Refusals::function("answer", 1, &[1], &[2])];
    nets.push(DigitalNetSpec::discrete("n2", 1, 1));
    assert!(Dag::build(&chain, &nets).is_ok());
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
    let mut engine = Refusals::engine(nets, "trio", ShapeParts::module_of::<Trio>(&TRIO, "trio"), discrete, events);
    engine.start().expect("the engine starts");
    Refusals::instant(&mut engine, DigitalTick(0)).expect("the first instant runs");
    engine.fire(DigitalNetId(3), DigitalTick(1)).expect("go is an event net");
    engine.drain_observations();
    Refusals::instant(&mut engine, DigitalTick(1)).expect("the instant runs");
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

#[test]
fn a_reshape_outside_the_cone_or_off_the_shadow_is_a_fault_naming_the_function() {
    // ABI §9.3: RESHAPE is legal for a function of the parameter cone on the shadow store, and a fault that names the
    // function in every other call. BitFaulty is outside any cone and answers RESHAPE to a known low `a`, which the inverter
    // in front of it makes of a high `x`.
    let front = vec![("front", Inverter::handle(), vec![("a", "x"), ("y", "m")]), ("f", BitFaulty::handle(), vec![("a", "m"), ("y", "out")])];
    let outside = Refusals::first_fault(front, |engine| {
        let input = PlanBinding::net_named(engine.plan(), "x");
        engine.host_commit(input, 0, &HIGH, DigitalTick(0)).expect("x is a net the host writes");
    });
    match outside {
        DigitalError::Fault { instance, message, .. } => {
            assert_eq!(instance, "f");
            assert!(message.contains("function `f.fail`") && message.contains("RESHAPE"), "{message}");
        }
        other => panic!("expected a fault naming the function, got {other:?}"),
    }
    // CheckedParameter is in the cone, called off the shadow: a host write that did not go through it
    let off_the_shadow = Refusals::first_fault(vec![("c", CheckedParameter::handle(), vec![])], |engine| {
        let parameter = PlanBinding::net_named(engine.plan(), "c.r");
        engine.host_commit(parameter, 0, &500.0f64.to_le_bytes(), DigitalTick(0)).expect("the parameter is a net the host writes");
    });
    match off_the_shadow {
        DigitalError::Fault { instance, message, .. } => {
            assert_eq!(instance, "c");
            assert!(message.contains("function `c.setup`") && message.contains("RESHAPE"), "{message}");
        }
        other => panic!("expected a fault naming the function, got {other:?}"),
    }
}
