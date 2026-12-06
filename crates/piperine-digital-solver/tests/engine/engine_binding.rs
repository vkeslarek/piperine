//! An engine over placed devices, and the instants it runs.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode, EngineOutcome};
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};

/// An engine over placed devices: its nets by name, its first instants and the instants it runs.
pub(crate) struct EngineBinding;

impl EngineBinding {
    /// The engine helper `engine`.
    pub(crate) fn engine(devices: Vec<Placed<'_>>) -> EngineDigital {
        EngineDigital::new(PlanBinding::bind_by_name(devices, TickResolution::default()).expect("binds"), DigitalLimits::default(), TimePointRule::default())
    }

    /// The net helper `net`.
    pub(crate) fn net(d: &EngineDigital, name: &str) -> DigitalNetId {
        PlanBinding::net_named(d.plan(), name)
    }

    /// The instant helper `instant`.
    pub(crate) fn instant(d: &mut EngineDigital, at: DigitalTick) -> EngineOutcome {
        d.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect("the instant runs")
    }

    /// The started helper `started`.
    pub(crate) fn started(mut d: EngineDigital) -> EngineDigital {
        d.start().unwrap();
        d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).unwrap();
        d
    }
}
