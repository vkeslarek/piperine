//! The nets only a variable of the host reads (docs/spec §17.2 rule 2): a change of one is no landing, unless the engine is asked to
//! end a step there, and then it is no time point; the owner takes their bytes when it evaluates the variables.

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::digital::Inverter;
use piperine_digital_solver::advance::DigitalAdvance;
use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::landing::{DigitalLandingCause, TimePointRule};
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use super::engine_binding::EngineBinding;

/// An inverter from `a` to `y`, whose input goes high at tick 5.
struct ObservedInverter;

impl ObservedInverter {
    /// The engine, its instant 0 run and what it changed taken; `y` is read by a variable of the host, and by the solve when
    /// `solved` says so.
    fn engine(solved: bool) -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], TickResolution::default(), |nets| {
            nets.iter_mut().filter(|net| net.name == "y").for_each(|net| (net.observed, net.analog_reads) = (true, solved));
        });
        let mut engine = EngineBinding::started(EngineDigital::new(plan.expect("binds"), DigitalLimits::default(), TimePointRule::default()));
        engine.take_observed();
        engine.host_commit(EngineBinding::net(&engine, "a"), 0, &HIGH, DigitalTick(5)).expect("the host may write `a`");
        engine
    }
}

#[test]
fn a_change_only_the_host_reads_is_no_landing() {
    let mut engine = ObservedInverter::engine(false);
    let y = EngineBinding::net(&engine, "y");
    assert_eq!(engine.advance(DigitalTick(9)).unwrap(), DigitalAdvance::Reached, "the look-ahead runs past it");
    assert_eq!(engine.take_observed(), [(y, LOW.to_vec())], "the owner is told of it");
    assert_eq!(engine.take_observed(), [], "once");
    engine.observe_again();
    assert_eq!(engine.take_observed(), [(y, LOW.to_vec())], "and again after it went back to a mark");

    // a net the solve reads too is the solve's
    let mut engine = ObservedInverter::engine(true);
    let landing = DigitalAdvance::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::AnalogReadChanged };
    assert_eq!(engine.advance(DigitalTick(9)).unwrap(), landing);
    assert_eq!(engine.take_observed(), [], "its change is delivered as a boundary");
}

#[test]
fn an_engine_that_lands_on_observed_nets_makes_no_time_point_of_it() {
    let mut engine = ObservedInverter::engine(false);
    engine.land_on_observed(true);
    let y = EngineBinding::net(&engine, "y");
    let landing = DigitalAdvance::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::Observed };
    assert_eq!(engine.advance(DigitalTick(9)).unwrap(), landing);
    assert!(!DigitalLandingCause::Observed.is_time_point());
    assert_eq!(engine.take_observed(), [(y, HIGH.to_vec())], "the instant is untouched: the value before it");
    EngineBinding::instant(&mut engine, DigitalTick(5));
    assert_eq!(engine.take_observed(), [(y, LOW.to_vec())]);
    assert_eq!(engine.advance(DigitalTick(9)).unwrap(), DigitalAdvance::Reached);
}
