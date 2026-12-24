//! Why a look-ahead stops before an instant (ABI §8.5, Annex D), and which rule decides it.

use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::run::Firing;
use crate::store::Store;

/// Why the look-ahead stopped before an instant: the instant is a landing, untouched, and the
/// analog step must end on its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DigitalLandingCause {
    /// A carrier the analog side reads changed at a microstep of the instant.
    AnalogReadChanged,
    /// A firing reaction reads a continuous pin itself.
    ContinuousRead,
    /// A firing reaction is flagged by the static reach analysis only: a statement without `LATER`
    /// on a net that reaches the analog side.
    DeclaredReach,
    /// A firing reaction is `IRREVERSIBLE` (R6).
    Irreversible,
    /// A host waiter's event fired (R7), or a net the host watches for changed as its watch asks.
    HostWaiter,
    /// The host waits for the instant's time (`EngineDigital::watch_host`): a time point.
    HostStop,
    /// The host's cancel flag is set (`EngineDigital::heed_cancel`), and no other cause makes the instant a landing.
    HostCancel,
    /// A net only a variable of the host reads changed (`EngineDigital::land_on_observed`), and no other cause makes the instant a
    /// landing.
    Observed,
}

impl DigitalLandingCause {
    /// Whether the instant is a time point of §17.2 rule 2 (R4). An `IRREVERSIBLE` reaction, a
    /// host waiter, a cancel and a value only the host reads land the step without making the instant a time point, so
    /// `settle` does not run there.
    pub fn is_time_point(&self) -> bool {
        !matches!(self, DigitalLandingCause::Irreversible | DigitalLandingCause::HostWaiter | DigitalLandingCause::HostCancel | DigitalLandingCause::Observed)
    }
}

/// Which rule makes a scheduled instant a landing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimePointRule {
    /// Land only where something observable happens: a carrier the analog side reads changed, or a
    /// firing reaction reads a continuous pin. A design with a reaction on `settle` or a host
    /// waiter keeps the `Declared` rule (ABI Annex D as implemented).
    #[default]
    Observable,
    /// Land on every instant the static reach analysis marks (R4 as declared).
    Declared,
}

/// The test of a look-ahead: after the functions of one microstep, is the instant a landing, and
/// why? Borrows what it reads, so the engine builds one per look-ahead without copying.
pub struct LandingTest<'a> {
    rule: TimePointRule,
    plan: &'a DigitalPlan,
    waited: &'a [DigitalNetId],
}

impl<'a> LandingTest<'a> {
    /// The test of `rule` over `plan` and the event nets a host waiter listens to (ABI Annex D). The
    /// rule in force is `Declared` whatever `rule` says when some pin is bound to `SETTLE` (a
    /// reaction on `settle`, or the event function that guards one) or a host waiter is
    /// registered: a settle phase or the host can see every time point.
    pub fn new(rule: TimePointRule, plan: &'a DigitalPlan, waited: &'a [DigitalNetId]) -> LandingTest<'a> {
        let seen = !plan.analysis().settle_nets().is_empty() || !waited.is_empty();
        let rule = if seen { TimePointRule::Declared } else { rule };
        LandingTest { rule, plan, waited }
    }

    /// The cause that makes the instant a landing after the functions of a microstep, or `None`
    /// when it may run ahead. `firing` are the reactions about to run, `analog_read_changed` says
    /// a carrier the analog side reads changed. The causes are tried in the order of the enum.
    pub fn after_functions(&self, store: &Store, firing: &[Firing], analog_read_changed: bool) -> Option<DigitalLandingCause> {
        let analysis = self.plan.analysis();
        let any = |test: &dyn Fn(&Firing) -> bool| firing.iter().any(test);
        if analog_read_changed {
            Some(DigitalLandingCause::AnalogReadChanged)
        } else if any(&|f| analysis.samples(f.instance as u32, f.reaction as u32)) {
            Some(DigitalLandingCause::ContinuousRead)
        } else if self.rule == TimePointRule::Declared && any(&|f| analysis.probes(f.instance as u32, f.reaction as u32)) {
            Some(DigitalLandingCause::DeclaredReach)
        } else if any(&|f| self.is_irreversible(f)) {
            Some(DigitalLandingCause::Irreversible)
        } else if self.waited.iter().any(|w| store.fired(*w)) {
            Some(DigitalLandingCause::HostWaiter)
        } else {
            None
        }
    }

    /// Whether the firing reaction is flagged `IRREVERSIBLE` (R6).
    fn is_irreversible(&self, firing: &Firing) -> bool {
        self.plan.readings[firing.instance].reactions.get(firing.reaction).is_some_and(|r| r.irreversible)
    }
}
