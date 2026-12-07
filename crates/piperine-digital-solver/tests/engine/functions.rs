//! Running the discrete functions (ABI §4 F3, §3.1 P2, §9 D1): dirty-driven evaluation
//! in the levelized order, relaxation of cycles through `RELAX` nets, and a
//! device fault carried with its code, tick and instance.

use piperine_device_fixtures::digital::{And2, CallCounts, CheckedParameter, DataFlipFlop, BitFaulty, Inverter, DriveDisjunction, Successor};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::{ObservationBuffer, ObserveObservation};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::run::{RunAmbient, DirtySet, FunctionRun};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;

/// A plan with the state `FunctionRun::run` needs, standing for a few microsteps of one instant.
struct FunctionEnvironment {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtySet,
    observation: ObservationBuffer,
    step: u32,
}

impl FunctionEnvironment {
    fn new(plan: DigitalPlan) -> FunctionEnvironment {
        let store = Store::new(&plan.nets);
        let dirty = DirtySet::none(&plan);
        FunctionEnvironment { plan, store, dirty, observation: ObservationBuffer::new(), step: 0 }
    }

    fn all_dirty(mut self) -> FunctionEnvironment {
        self.dirty = DirtySet::all(&self.plan);
        self
    }

    fn net(&self, name: &str) -> DigitalNetId {
        PlanBinding::net_named(&self.plan, name)
    }

    /// The host writes `bytes` to the net called `name` in the current microstep.
    fn write(&mut self, name: &str, bytes: &[u8]) {
        let id = self.net(name);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).write_net(id, 0, bytes, (DigitalTick(5), self.step));
    }

    fn run(&mut self) -> Result<(), DigitalError> {
        let amb = RunAmbient::at(DigitalTick(5), 1e-15);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).run((DigitalTick(5), self.step), &amb)?;
        self.observation.flush();
        Ok(())
    }

    fn next_microstep(&mut self) {
        self.store.begin_microstep();
        self.step += 1;
    }

    fn value(&self, name: &str) -> Vec<u8> {
        self.store.value(self.net(name)).to_vec()
    }
}

#[test]
fn a_function_runs_when_a_read_net_changed() {
    // C11
    CallCounts::reset();
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])]));
    e.write("a", &HIGH);
    e.run().unwrap();
    assert_eq!(CallCounts::of("inverter").0, 1);
    assert_eq!(e.value("y"), LOW, "a known high in, a known low out");
    e.next_microstep();
    e.write("a", &LOW);
    e.run().unwrap();
    assert_eq!(CallCounts::of("inverter").0, 2);
    assert_eq!(e.value("y"), HIGH);
}

#[test]
fn functions_run_after_every_writer_of_their_reads() {
    // a chain a -> inv1 -> m -> inv2 -> z listed with the sink first runs in one pass
    CallCounts::reset();
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("sink", Inverter::handle(), vec![("a", "m"), ("y", "z")]),
        ("src", Inverter::handle(), vec![("a", "a"), ("y", "m")]),
    ]))
    .all_dirty();
    e.write("a", &LOW);
    e.run().unwrap();
    assert_eq!(e.value("m"), HIGH);
    assert_eq!(e.value("z"), LOW, "the sink saw the new m in the same microstep");
    assert_eq!(CallCounts::of("inverter").0, 2, "each ran once");
}

#[test]
fn a_function_with_unchanged_inputs_is_not_called() {
    // C12
    CallCounts::reset();
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])]));
    e.write("a", &HIGH);
    e.run().unwrap();
    e.next_microstep();
    e.run().unwrap();
    assert_eq!(CallCounts::of("inverter").0, 1, "nothing changed in the second microstep");
    e.next_microstep();
    e.write("a", &HIGH); // the same bytes: not a change
    e.run().unwrap();
    assert_eq!(CallCounts::of("inverter").0, 1);
}

#[test]
fn every_function_runs_once_at_the_first_instant() {
    CallCounts::reset();
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ("and", And2::handle(), vec![("a", "a"), ("b", "b"), ("y", "z")]),
    ]))
    .all_dirty();
    e.run().unwrap();
    assert_eq!(CallCounts::of("inverter").0, 1);
    assert_eq!(CallCounts::of("and2").0, 1);
    assert_eq!(e.value("y"), HIGH, "the inverter of a zero input is high");
    e.next_microstep();
    e.run().unwrap();
    assert_eq!((CallCounts::of("inverter").0, CallCounts::of("and2").0), (1, 1), "and no more");
}

#[test]
fn an_absent_optional_pin_reads_zero_bytes() {
    // d1 of the resolver is OPTIONAL and unbound: it reads as zero bytes
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![("r", DriveDisjunction::handle(), vec![("d0", "d0"), ("v", "v")])]));
    e.write("d0", &HIGH);
    e.run().unwrap();
    assert_eq!(e.value("v"), HIGH, "d0 alone decides");
    e.next_microstep();
    e.write("d0", &LOW);
    e.run().unwrap();
    assert_eq!(e.value("v"), LOW, "neither drive is high");
}

#[test]
fn a_relax_group_settles_within_its_bound() {
    // C16: one RELAX net in the cycle, so at most two passes
    CallCounts::reset();
    let mut e = FunctionDesigns::keeper(&HIGH);
    e.run().unwrap();
    assert_eq!(e.value("v"), HIGH);
    assert_eq!(e.value("d"), HIGH);
    assert_eq!(CallCounts::of("resolver").0, 2, "one pass that moves, one that does not");
    // the net `d` changed once for the run, from nothing to high
    let changes: Vec<_> = e
        .observation
        .list()
        .iter()
        .filter(|o| matches!(o, ObserveObservation::Change { net, .. } if net == "d"))
        .collect();
    assert_eq!(changes.len(), 1, "one change of d, not one per pass: {changes:?}");
}

#[test]
fn a_moving_loop_is_e0511_not_a_value_made_up() {
    // C17, ABI §9 D1: v = d | LOW, d = not v never settles; a loop that still moves after the
    // bounded passes is `E0511`, never a value made up
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("res", DriveDisjunction::handle(), vec![("d0", "d"), ("d1", "e"), ("v", "v")]),
        ("inv", Inverter::handle(), vec![("a", "v"), ("y", "d")]),
    ]))
    .all_dirty();
    e.write("e", &LOW);
    let error = e.run().expect_err("a loop that does not settle is E0511");
    assert!(error.to_string().contains("E0511") && error.to_string().contains("did not settle"), "{error}");
}

#[test]
fn a_counter_that_always_moves_is_e0511() {
    // C17: a counter field that always moves has nothing to fall back to: the loop is `E0511`
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![("s", Successor::handle(), vec![("a", "x"), ("y", "x")])])).all_dirty();
    match e.run() {
        Err(DigitalError::Unsettled { code: "E0511", drives, .. }) => assert_eq!(drives, ["x"], "the loop's drive is named"),
        other => panic!("expected E0511, got {other:?}"),
    }
}

#[test]
fn a_function_fault_carries_code_tick_and_instance() {
    // C25: BitFaulty sits behind an inverter, outside the parameter cone
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("front", Inverter::handle(), vec![("a", "x"), ("y", "m")]),
        ("f", BitFaulty::handle(), vec![("a", "m"), ("y", "out")]),
    ]))
    .all_dirty();
    e.write("x", &LOW); // m = high: a FAULT
    match e.run() {
        Err(DigitalError::Fault { code, message, tick, instance }) => {
            assert_eq!((code, message.as_str(), tick, instance.as_str()), (7, "boom", 5, "f"));
        }
        other => panic!("expected a fault, got {other:?}"),
    }
    // RESHAPE outside the cone is the same error
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("front", Inverter::handle(), vec![("a", "x"), ("y", "m")]),
        ("f", BitFaulty::handle(), vec![("a", "m"), ("y", "out")]),
    ]))
    .all_dirty();
    e.write("x", &HIGH); // m = low: a RESHAPE
    match e.run() {
        Err(DigitalError::Fault { tick, instance, message, .. }) => {
            assert_eq!((tick, instance.as_str()), (5, "f"));
            assert!(message.contains("another shape"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
}

#[test]
fn a_reshape_outside_the_cone_or_off_the_shadow_is_a_fault_naming_the_function() {
    // ABI §9.3: RESHAPE is legal for a function of the parameter cone on the shadow store, and a fault that names the
    // function in every other call: BitFaulty is outside any cone; CheckedParameter is in the cone, called off the shadow.
    let mut outside = FunctionEnvironment::new(FunctionDesigns::plan(vec![
        ("front", Inverter::handle(), vec![("a", "x"), ("y", "m")]),
        ("f", BitFaulty::handle(), vec![("a", "m"), ("y", "out")]),
    ]))
    .all_dirty();
    outside.write("x", &HIGH);
    match outside.run() {
        Err(DigitalError::Fault { instance, message, .. }) => {
            assert_eq!(instance, "f");
            assert!(message.contains("function `f.fail`") && message.contains("RESHAPE"), "{message}");
        }
        other => panic!("expected a fault naming the function, got {other:?}"),
    }
    let mut off_the_shadow = FunctionEnvironment::new(FunctionDesigns::plan(vec![("c", CheckedParameter::handle(), vec![])])).all_dirty();
    off_the_shadow.write("c.r", &500.0f64.to_le_bytes());
    match off_the_shadow.run() {
        Err(DigitalError::Fault { instance, message, .. }) => {
            assert_eq!(instance, "c");
            assert!(message.contains("function `c.setup`") && message.contains("RESHAPE"), "{message}");
        }
        other => panic!("expected a fault naming the function, got {other:?}"),
    }
}

#[test]
fn changed_is_zero_one_microstep_later() {
    // the flip-flop's edge function reads CHANGED and fires `rise`
    let mut e = FunctionEnvironment::new(FunctionDesigns::plan(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]));
    let rise = e.net("ff.rise");
    e.write("clk", &LOW); // zero to low is no change, so no edge
    e.run().unwrap();
    assert!(!e.store.fired(rise));
    e.next_microstep();
    e.write("clk", &HIGH);
    e.run().unwrap();
    assert!(e.store.fired(rise), "a rising edge in the microstep of the change");
    e.next_microstep();
    assert!(!e.store.changed(e.net("clk")));
    e.dirty = DirtySet::all(&e.plan); // force the function to run again
    e.run().unwrap();
    assert!(!e.store.fired(rise), "the same clk, CHANGED read 0: no edge");
}

// ─── The environment (feature `solver-crossings`, ENV-02) ───────────────────

/// Reads the environment: a discrete function writes `GMIN` and `SOURCE_SCALE` to `fg` and
/// `fs`; a reaction on `START` commits them to `rg` and `rs`.
/// pins: fg=0, fs=1, rg=2, rs=3 (PORT F64); start=4 (GLOBAL START)
/// fn 0 "env": reads [GMIN, SOURCE_SCALE] writes [fg, fs]
/// reaction 0 "env": on [start] reads [GMIN, SOURCE_SCALE] writes [S0 {rg}, S1 {rs}]
struct Environment;
static ENV_MODULE: std::sync::OnceLock<piperine_abi::raw::RawDeviceType> = std::sync::OnceLock::new();

impl DeviceImplementation for Environment {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: std::sync::OnceLock<SharedShape> = std::sync::OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FunctionDesigns::environment_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Environment, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (g, s) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?);
        frame.write(WritePosition::at(0), &g)?;
        frame.write(WritePosition::at(1), &s)
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let (g, s) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&g, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(1)).commit(&s, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn reactions_and_functions_read_the_continuation_values() {
    // ENV-02 (ABI §4.2): a reaction and a discrete function read GMIN and SOURCE_SCALE as the
    // owner set them; 0 and 1 until it does
    use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
    use piperine_digital_solver::landing::TimePointRule;
    use piperine_digital_solver::limits::DigitalLimits;
    let read = |set: Option<(f64, f64)>| {
        let handle = piperine_abi::caller::DeviceHandle::create(ShapeParts::module_of::<Environment>(&ENV_MODULE, "Environment"), &[]).expect("creates");
        let plan = PlanBinding::bind_by_name(vec![("env", handle, vec![])], TickResolution::default()).expect("binds");
        let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        if let Some((g, s)) = set {
            d.set_continuation(g, s);
        }
        d.start().unwrap();
        d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect("the instant runs");
        let f = |name: &str| f64::from_le_bytes(d.read(PlanBinding::net_named(d.plan(), name)).try_into().expect("an F64"));
        [f("env.fg"), f("env.fs"), f("env.rg"), f("env.rs")]
    };
    assert_eq!(read(Some((2e-12, 0.25))), [2e-12, 0.25, 2e-12, 0.25], "function then reaction, as set");
    assert_eq!(read(None), [0.0, 1.0, 0.0, 1.0], "0 and 1 until set");
}

/// The plans and designs of the function tests: a keeper loop and the environment shape.
struct FunctionDesigns;

impl FunctionDesigns {
    /// The plan helper `plan`.
    fn plan(devices: Vec<Placed<'_>>) -> DigitalPlan {
        PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the fixture plan binds")
    }

    /// The feedback loop `v = d | e`, `d = v` through a resolver and an AND, with `d` a `RELAX` net.
    fn keeper(e_value: &[u8]) -> FunctionEnvironment {
        let mut env = FunctionEnvironment::new(FunctionDesigns::plan(vec![
            ("res", DriveDisjunction::handle(), vec![("d0", "d"), ("d1", "e"), ("v", "v")]),
            ("keep", And2::handle(), vec![("a", "v"), ("b", "v"), ("y", "d")]),
        ]));
        env.write("e", e_value);
        env
    }

    /// The environment shape helper `environment_shape`.
    fn environment_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let [fg, fs, rg, rs] = ["fg", "fs", "rg", "rs"].map(|name| {
            let position = match name { "fg" => 0, "fs" => 1, "rg" => 2, _ => 3 };
            builder.discrete_pin(DiscretePinSpecification::new(name, &F64, Linkage::port(position)))
        });
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let mut env = FunctionSpecification::new("env").origin("functions.rs");
        env.read::<f64>(Read::minimum_conductance());
        env.read::<f64>(Read::source_scale());
        env.write::<f64>(Write::discrete_pin_value(fg));
        env.write::<f64>(Write::discrete_pin_value(fs));
        builder.function(env);
        let mut reaction = ReactionSpecification::new("env").origin("functions.rs");
        reaction.triggered_by(start);
        reaction.read::<f64>(Read::minimum_conductance());
        reaction.read::<f64>(Read::source_scale());
        reaction.commit_site(CommitSiteSpecification::discrete_pin(rg, 0, 8));
        reaction.commit_site(CommitSiteSpecification::discrete_pin(rs, 0, 8));
        builder.reaction(reaction);
        builder.freeze().expect("the environment freezes")
    }
}
