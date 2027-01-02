//! Host writes, the parameter cone and the shadow (ABI §5.2, §9.3, §9.4, §4.3, §6.4): a host write is a commit at microstep 0, a `STRUCTURAL`
//! write mid-run is refused, a param write is checked on a copy of the store
//! first.

use super::engine_binding::EngineBinding;
use piperine_device_fixtures::digital::{CheckedParameter, Inverter, Setter};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, Write};
use piperine_digital_solver::advance::DigitalAdvance;
use piperine_digital_solver::landing::{DigitalLandingCause, TimePointRule};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode, EngineShadow};
use piperine_digital_solver::net::DigitalNetSpec;
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::limits::DigitalLimits;

use std::sync::OnceLock;

#[test]
fn a_host_write_is_a_commit_at_microstep_zero() {
    // C39
    let mut d = EngineBinding::started(HostEngine::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], |_| {}));
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(5)).unwrap();
    assert_eq!(d.read(EngineBinding::net(&d, "a")), [0], "queued, not applied");
    assert_eq!(d.next_due(), Some(DigitalTick(5)));
    d.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).unwrap();
    assert_eq!(d.read(EngineBinding::net(&d, "a")), HIGH);
    assert_eq!(d.read(EngineBinding::net(&d, "y")), LOW, "and its readers ran in the same microstep");
    let changes: Vec<_> = d
        .observations()
        .iter()
        .filter_map(|o| match o {
            ObserveObservation::Change { net, at, .. } if at.0 == DigitalTick(5) => Some((net.as_str(), at.1)),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [("a", 0), ("y", 0)], "both at (5, 0)");
}

#[test]
fn a_structural_param_write_during_a_run_is_refused() {
    // C40
    let structural = |nets: &mut Vec<DigitalNetSpec>| nets.iter_mut().find(|n| n.name == "c.r").unwrap().structural = true;
    let mut d = HostEngine::engine_with(vec![("c", CheckedParameter::handle(), vec![])], structural);
    // between runs the write is a plain commit
    d.host_commit(EngineBinding::net(&d, "c.r"), 0, &HostEngine::f64_bytes(2.0), DigitalTick(0)).expect("no run in progress");
    d.start().unwrap();
    let before = d.checkpoint();
    match d.host_commit(EngineBinding::net(&d, "c.r"), 0, &HostEngine::f64_bytes(3.0), DigitalTick(4)) {
        Err(DigitalError::HostWrite { net, .. }) => assert_eq!(net, "c.r"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(d.checkpoint(), before, "nothing changed");
    // a net that is not structural still takes the write
    d.host_commit(EngineBinding::net(&d, "c.ok"), 0, &HIGH, DigitalTick(4)).expect("not structural");
}

#[test]
fn the_cone_is_the_functions_fed_by_params_and_globals_only() {
    let d = HostEngine::engine_with(
        vec![
            ("c", CheckedParameter::handle(), vec![]),                                           // reads a PARAM: in
            ("chain", Inverter::handle(), vec![("a", "c.ok"), ("y", "chained")]),       // through a cone function: in
            ("port", Inverter::handle(), vec![("a", "driven"), ("y", "p")]),            // a net the host drives as a port: out
            ("set", Setter::handle(), vec![("up", "up"), ("out", "stmt")]),
            ("stmt", Inverter::handle(), vec![("a", "stmt"), ("y", "s")]),              // fed by a reaction's statement: out
            ("after", Inverter::handle(), vec![("a", "p"), ("y", "downstream")]),       // fed by an outside function: out
        ],
        |_| {},
    );
    let plan = d.plan();
    let in_cone = |path: &str| {
        let i = plan.instances.iter().position(|i| i.path == path).unwrap() as u32;
        plan.in_cone(i, 0)
    };
    assert!(in_cone("c"));
    assert!(in_cone("chain"), "fed through a function of the cone");
    assert!(!in_cone("port"), "a port bound to a net something may write");
    assert!(!in_cone("stmt"), "an input reachable from a reaction's statement");
    assert!(!in_cone("after"), "an input from a function outside the cone");
}

#[test]
fn a_false_check_refuses_the_write_and_changes_nothing() {
    // C41
    let d = EngineBinding::started(HostEngine::engine_with(vec![("c", CheckedParameter::handle(), vec![])], |_| {}));
    let r = EngineBinding::net(&d, "c.r");
    assert_eq!(d.read(r), HostEngine::f64_bytes(1.0), "the default");
    assert_eq!(d.read(EngineBinding::net(&d, "c.ok")), HIGH);
    let before = d.checkpoint();
    assert_eq!(d.shadow(r, 0, &HostEngine::f64_bytes(-1.0)).unwrap(), EngineShadow::Refused { check: "c.ok".into() });
    assert_eq!(d.checkpoint(), before, "the shadow changed nothing");
    assert_eq!(d.read(r), HostEngine::f64_bytes(1.0));
    assert_eq!(d.shadow(r, 0, &HostEngine::f64_bytes(2.0)).unwrap(), EngineShadow::Accept, "a good value passes");
    // a net outside the cone is an ordinary write
    assert_eq!(d.shadow(EngineBinding::net(&d, "c.ok"), 0, &LOW).unwrap(), EngineShadow::Accept);
}

#[test]
fn writes_made_together_are_judged_on_the_values_they_leave() {
    let placed = vec![("c", CheckedParameter::handle(), vec![]), ("d", CheckedParameter::handle(), vec![])];
    let d = EngineBinding::started(HostEngine::engine_with(placed, |_| {}));
    let (first, second) = (EngineBinding::net(&d, "c.r"), EngineBinding::net(&d, "d.r"));
    let [good, bad] = [2.0, -1.0].map(HostEngine::f64_bytes);
    let before = d.checkpoint();
    assert_eq!(d.shadow_together(&[(first, 0, good.as_slice()), (second, 0, good.as_slice())]).unwrap(), EngineShadow::Accept);
    for writes in [[(first, 0, good.as_slice()), (second, 0, bad.as_slice())], [(second, 0, bad.as_slice()), (first, 0, good.as_slice())]] {
        assert_eq!(d.shadow_together(&writes).unwrap(), EngineShadow::Refused { check: "d.ok".into() });
    }
    // a value a later write replaces is judged by none
    assert_eq!(d.shadow_together(&[(first, 0, bad.as_slice()), (first, 0, good.as_slice())]).unwrap(), EngineShadow::Accept);
    assert_eq!(d.shadow_together(&[]).unwrap(), EngineShadow::Accept);
    assert_eq!(d.checkpoint(), before, "the shadow changed nothing");
}

#[test]
fn reshape_on_the_shadow_names_the_instance_and_changes_nothing() {
    // C42
    let d = EngineBinding::started(HostEngine::engine_with(vec![("c", CheckedParameter::handle(), vec![])], |_| {}));
    let before = d.checkpoint();
    assert_eq!(d.shadow(EngineBinding::net(&d, "c.r"), 0, &HostEngine::f64_bytes(500.0)).unwrap(), EngineShadow::Reshape { instance: "c".into() });
    assert_eq!(d.checkpoint(), before);
    assert_eq!(d.read(EngineBinding::net(&d, "c.r")), HostEngine::f64_bytes(1.0));
}

#[test]
fn a_waited_event_suspends_its_instant_until_the_host_answers() {
    // ABI Annex D: a host watch on an event suspends the instant that fires it.
    let mut d = EngineBinding::started(HostEngine::engine_with(
        vec![
            ("set", Setter::handle(), vec![("up", "up"), ("out", "out")]),
            ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ],
        |_| {},
    ));
    let up = EngineBinding::net(&d, "up");
    EngineBinding::watch(&mut d, &[up]);
    d.fire(up, DigitalTick(5)).unwrap();
    // The look-ahead stops before the instant, untouched: a landing that is not a time point.
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::HostWaiter });
    assert_eq!(d.read(EngineBinding::net(&d, "out")), [0]);

    let limit = EngineHorizon::uniform(DigitalTick(10));
    let first = d.run_instant(DigitalTick(5), &[], limit, EngineMode::default()).unwrap();
    assert_eq!(EngineBinding::suspended(&first), [0], "suspended after the microstep `up` fired in");
    assert_eq!(d.read(EngineBinding::net(&d, "out")), [0], "the setter's commit waits for the next microstep");
    // The host answers: its write is due at the microstep the instant continues at.
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(5)).unwrap();
    let rest = d.run_instant(DigitalTick(5), &[], limit, EngineMode::default()).unwrap();
    assert!(rest.host_stop.is_none());
    assert_eq!(d.read(EngineBinding::net(&d, "out")), HIGH);
    assert_eq!(d.read(EngineBinding::net(&d, "a")), HIGH);
    assert_eq!(d.read(EngineBinding::net(&d, "y")), LOW, "the host's write ran its readers");
    let at_a: Vec<_> = d
        .observations()
        .iter()
        .filter_map(|o| match o {
            ObserveObservation::Change { net, at, .. } if net.as_str() == "a" => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(at_a, vec![(DigitalTick(5), 1)], "applied at the next microstep of the instant");
    assert_eq!(d.next_due(), None, "nothing left over");
}

/// An engine whose nets the host writes, and the bytes of an `f64`.
struct HostEngine;

impl HostEngine {
    /// The engine with helper `engine_with`.
    fn engine_with(devices: Vec<Placed<'_>>, adjust: impl FnOnce(&mut Vec<DigitalNetSpec>)) -> EngineDigital {
        EngineDigital::new(PlanBinding::bind_by_name_with(devices, TickResolution::default(), adjust).expect("binds"), DigitalLimits::default(), TimePointRule::default())
    }

    /// The f64 bytes helper `f64_bytes`.
    fn f64_bytes(v: f64) -> [u8; 8] {
        v.to_le_bytes()
    }
}

/// A device with two where conditions over one parameter.
/// pins: r=0 (PARAM F64, default 1.0); small=1, whole=2 (PRIVATE BIT, WHERE_CONDITION)
/// fn 0 "conditions": reads [r] writes [small = r < 50, whole = r is a whole number]
struct TwoConditions;

impl TwoConditions {
    /// The default of `r`.
    const ONE: [u8; 8] = 1.0f64.to_le_bytes();

    /// The shape of `TwoConditions`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&Self::ONE));
        let mut conditions = FunctionSpecification::new("conditions");
        conditions.read::<f64>(Read::discrete_pin_value(r));
        for name in ["small", "whole"] {
            let pin = builder.discrete_pin(DiscretePinSpecification::new(name, &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
            conditions.write::<u8>(Write::discrete_pin_value(pin));
        }
        builder.function(conditions);
        builder.freeze().expect("the shape of the two conditions freezes")
    }

    /// An instance of the device.
    fn handle() -> DeviceHandle {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        DeviceHandle::create(ShapeParts::module_of::<TwoConditions>(&MODULE, "two_conditions"), &[]).expect("the device creates")
    }
}

impl DeviceImplementation for TwoConditions {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TwoConditions::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TwoConditions, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let r = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &u8::from(r < 50.0))?;
        frame.write(WritePosition::at(1), &u8::from(r.fract() == 0.0))
    }
}

#[test]
fn a_write_is_judged_by_every_where_condition_of_every_instance() {
    // ABI §9.4: one shared parameter, which `c` wants positive and `e` under 50 and whole. Each condition alone refuses a write the
    // others let pass, whichever instance is placed first
    for swapped in [false, true] {
        let mut placed: Vec<Placed<'_>> = vec![("c", CheckedParameter::handle(), vec![("r", "card")]), ("e", TwoConditions::handle(), vec![("r", "card")])];
        if swapped {
            placed.swap(0, 1);
        }
        let d = EngineBinding::started(HostEngine::engine_with(placed, |_| {}));
        let card = EngineBinding::net(&d, "card");
        for (value, check) in [(-1.0, "c.ok"), (60.0, "e.small"), (2.5, "e.whole")] {
            assert_eq!(d.shadow(card, 0, &HostEngine::f64_bytes(value)).unwrap(), EngineShadow::Refused { check: check.into() }, "{value}");
        }
        assert_eq!(d.shadow(card, 0, &HostEngine::f64_bytes(2.0)).unwrap(), EngineShadow::Accept, "every condition holds");
    }
}
