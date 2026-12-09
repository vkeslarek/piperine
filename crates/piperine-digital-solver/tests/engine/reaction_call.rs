//! The call of a reaction (design §6.4, SA §5.1): it borrows its instance's reading and bindings, and the microstep
//! reuses its lists, so a reaction call clones nothing of its instance; every commit the engine refuses keeps the
//! text it had before.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::BIT;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, WritePosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Write};
use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::digital::{DataFlipFlop, Odd, Rogue, Timer};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{DigitalBinding, DigitalInstancePlan, DigitalPlan};
use piperine_digital_solver::tick::TickResolution;
use crate::microstep_environment::MicrostepEnvironment;

/// The reaction calls of these tests.
struct ReactionCalls;

impl ReactionCalls {
    /// Fires the event net `net`, runs the reactions of the microstep and starts the next one at the same instant: the
    /// text of their failure, if any.
    fn fire(calls: &mut MicrostepEnvironment, net: DigitalNetId) -> Option<String> {
        calls.fire_net(net);
        let ran = calls.react();
        calls.store.begin_microstep();
        ran.err().map(|error| error.to_string())
    }

    /// The text of the refusal of the commit the reactions on the event net called `event` make.
    fn refusal(mut calls: MicrostepEnvironment, event: &str) -> String {
        let net = calls.net(event);
        ReactionCalls::fire(&mut calls, net).expect("the commit is refused")
    }
}

/// On `go` commits 1 to element 2 of its array pin `mem` of four elements.
///
/// pins: mem=0 (PORT BIT, 4 elements); go=0 (private event); reaction 0 on [go], site S0 {mem}.
struct ElementCommitter;
static ELEMENT_COMMITTER: OnceLock<RawDeviceType> = OnceLock::new();

impl ElementCommitter {
    /// The shape every `ElementCommitter` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mem = builder.discrete_pin(DiscretePinSpecification::new("mem", &BIT, Linkage::port(0)).element_count(4));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let mut commit = ReactionSpecification::new("commit");
        commit.triggered_by(go);
        commit.commit_site(CommitSiteSpecification::discrete_pin(mem, 0, 1));
        builder.reaction(commit);
        builder.freeze().expect("the element committer freezes")
    }
}

impl DeviceImplementation for ElementCommitter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ElementCommitter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ElementCommitter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).element(2).commit(&1u8, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// A function that writes 1 to its one pin `bit`.
///
/// pins: bit=0 (PORT BIT).  fn 0 "hold": writes [bit]
struct BitHolder;
static BIT_HOLDER: OnceLock<RawDeviceType> = OnceLock::new();

impl BitHolder {
    /// The shape every `BitHolder` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let bit = builder.discrete_pin(DiscretePinSpecification::new("bit", &BIT, Linkage::port(0)));
        let mut hold = FunctionSpecification::new("hold");
        hold.write::<u8>(Write::discrete_pin_value(bit));
        builder.function(hold);
        builder.freeze().expect("the bit holder freezes")
    }
}

impl DeviceImplementation for BitHolder {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BitHolder::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((BitHolder, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.write(WritePosition::at(0), &1u8)
    }
}

/// The array plan of the refusal of an element a function writes.
struct ElementPlans;

impl ElementPlans {
    /// An instance named `path` of the device type `module`, its discrete and event pins bound as given.
    fn instance(path: &str, module: &'static RawDeviceType, discrete: Vec<DigitalBinding>, event: Vec<DigitalBinding>) -> DigitalInstancePlan {
        let pins = PinTables { continuous: Vec::new(), discrete, event };
        DigitalInstancePlan { path: path.to_string(), handle: DeviceHandle::create(module, &[]).expect("a fixture device creates"), pins }
    }

    /// The array net `lines` (net 0, eight elements), the event `go` (net 1), an `ElementCommitter` `bank` whose
    /// `mem` is the first four elements of `lines`, and a `BitHolder` `holder` whose function writes element 2 of
    /// `lines`: the bind rules cannot tell which element a statement names, so the plan binds.
    fn plan() -> DigitalPlan {
        let nets = vec![DigitalNetSpec::array("lines", 1, 1, 8), DigitalNetSpec::event("go")];
        let committer = ShapeParts::module_of::<ElementCommitter>(&ELEMENT_COMMITTER, "element_committer");
        let holder = ShapeParts::module_of::<BitHolder>(&BIT_HOLDER, "bit_holder");
        let window = DigitalBinding::ArrayWindow { net: DigitalNetId(0), first: 0, length: 4 };
        let instances = vec![
            ElementPlans::instance("bank", committer, vec![window], vec![DigitalBinding::Net(DigitalNetId(1))]),
            ElementPlans::instance("holder", holder, vec![DigitalBinding::ArrayElement { net: DigitalNetId(0), element: 2 }], vec![]),
        ];
        DigitalPlan::bind(nets, instances, TickResolution::default()).expect("the array plan binds")
    }
}

#[test]
fn a_reaction_call_clones_nothing_of_its_instance() {
    let mut calls = MicrostepEnvironment::of_devices(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    calls.write("d", &[1]);
    let rise = PlanBinding::net_named(&calls.plan, "ff.rise");
    assert_eq!(ReactionCalls::fire(&mut calls, rise), None, "the first edge");
    let warm = calls.plan.microstep_scratch_capacity();
    assert!(warm > 0, "the microstep holds its lists");
    for _ in 0..1_000 {
        assert_eq!(ReactionCalls::fire(&mut calls, rise), None);
    }
    let commits = calls.observation.list().iter().filter(|o| matches!(o, ObserveObservation::Commit { .. })).count();
    assert_eq!(commits, 1_001, "every edge made its commit");
    assert_eq!(calls.plan.microstep_scratch_capacity(), warm, "no reaction call grew the microstep's lists");
}

#[test]
fn every_refusal_of_a_commit_has_the_text_of_before() {
    let refusal = ReactionCalls::refusal;
    // a statement the reaction does not have, and bytes outside the statement's range
    assert_eq!(refusal(MicrostepEnvironment::of_devices(vec![("o", Rogue::handle(), vec![])]), "o.go1"), "fault 0 in `o` at tick 5: reaction 1 committed through statement 9, which it does not have");
    assert_eq!(refusal(MicrostepEnvironment::of_devices(vec![("o", Rogue::handle(), vec![])]), "o.go0"), "fault 0 in `o` at tick 5: reaction 0 statement 0 committed bytes 0..3 outside its declared range 0..1");
    // a LATER statement committed below its bound
    assert_eq!(refusal(MicrostepEnvironment::of_devices(vec![("o", Odd::handle(), vec![])]), "o.e0"), "fault 0 in `o` at tick 5: reaction 0 statement 0 is LATER with a bound of 0.000000001 s and committed after 0.0000000005 s");
    // a NaN delay
    let mut timer = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    timer.write("t.half", &f64::NAN.to_le_bytes());
    assert_eq!(refusal(timer, "t.tick"), "E0435: NaN delay in statement 0 of `t`");
    // an element a function writes (P1 per element); an element the pin's binding does not have is refused before
    // the engine sees it, by the lens (an element past the pin's count) and at bind (P4: a window as long as the pin)
    let mut clash = MicrostepEnvironment::new(ElementPlans::plan());
    assert_eq!(ReactionCalls::fire(&mut clash, DigitalNetId(1)).expect("element 2 is refused"), "fault 0 in `bank` at tick 5: reaction 0 statement 0 committed element 2 of array net `lines`, which a function writes (P1: one writer per element)");
}
