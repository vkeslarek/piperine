//! An engine over placed devices, and the instants it runs.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_digital_solver::host_watch::{HostWatch, WatchCondition};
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

    /// The host waits for a change of each net of `nets` from now on, the wait of each its position.
    pub(crate) fn watch(d: &mut EngineDigital, nets: &[DigitalNetId]) {
        let watches = (0..).zip(nets).map(|(wait, net)| (wait, HostWatch { place: (*net, None), condition: WatchCondition::Change }));
        d.watch_host(watches.collect(), None);
    }

    /// The waits that suspended the part of an instant that gave `outcome`; empty when it ran to its end.
    pub(crate) fn suspended(outcome: &EngineOutcome) -> Vec<u32> {
        outcome.host_stop.as_ref().map_or_else(Vec::new, |stop| stop.fired.clone())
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
