//! The options of a transient: its time span, its step bounds, what it records and keeps.

use piperine_digital_solver::tick::TickResolution;

use crate::analyses::gradient::GradientRequest;
use crate::protocol::CancelFlags;

/// What a transient keeps of the steps it takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    /// One `TransientStep` per accepted step (the default).
    #[default]
    Every,
    /// The last accepted step only, with its re-entry state: a run whose host reads the steps
    /// through a `StepObserver` holds nothing per step.
    Last,
}

/// Which steps of a transient carry the state a later run re-enters from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reentry {
    /// Every recorded step (the default): any of them can be re-entered.
    #[default]
    EveryStep,
    /// The last step only: the other steps carry none, and a run that records many steps holds
    /// one state instead of one per step.
    LastStep,
}

/// Which tick's instant runs at an exact stop (§15). A run that continues one to the next exact stop counts its ticks
/// from the tick that one ended at, so that two periods of a periodic steady state end after the same instants (§16.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExactStop {
    /// The tick nearest the stop.
    Nearest,
    /// The tick nearest the stop, or the one after the stop when the run would take fewer ticks than these.
    AtLeast(i64),
    /// The tick nearest the stop, or an earlier one when the run would take more ticks than these.
    AtMost(i64),
}

/// What a transient runs: its time span, its step bounds, what it records and which steps it keeps.
#[derive(Clone)]
pub struct TransientAnalysisOptions {
    /// Simulation stop time
    pub stop_time: f64,

    /// Initial timestep for the adaptive stepper (SPICE has been adaptive
    /// since v2; the integrator varies `dt` from here via the step controller).
    /// A user-supplied `.step` becomes this initial value.
    pub time_step: f64,

    /// Minimum allowed timestep (default: 1e-15 seconds)
    pub min_time_step: f64,

    /// Hard budget on time-loop iterations (accepted + rejected attempts).
    /// Default 2_000_000 — far above any healthy run, low enough that a
    /// stepper that collapses onto `dt_min` fails loud in seconds instead of
    /// grinding for hours with unbounded memory growth.
    ///
    /// Without this cap `solve()`'s `while current_time < stop_time` has no
    /// termination guarantee against a stepper that keeps retrying: a Newton failure of
    /// a step already at the `dt_min` floor fails the run (`E0508`), so this is
    /// the backstop for a controller that never reaches it.
    pub max_steps: usize,

    /// Maximum allowed timestep (default: stop_time / 100)
    pub max_time_step: f64,

    /// Earliest time at which a step is *recorded* (host `run_tran` `start`
    /// `TranConfig.start`). The solver still integrates from t=0 — the state
    /// evolution matters — but steps with `t < record_from` are dropped from
    /// the result (ngspice `.tran tstart tstop` semantics). Defaults to 0
    /// (record everything, the pre-existing behavior).
    pub record_from: f64,

    /// Simulation start time (default 0). The integrator's clock starts
    /// here — `$abstime`, breakpoints, and scheduled sets are all absolute
    /// times. Used by a host restarting a transient from `t` after a
    /// structural rebuild; the starting state comes from the
    /// initial operating point overlaid with `apply_initial_conditions`.
    pub start_time: f64,

    /// Opt-in per-step recording of device runtime banks (state/vars),
    /// keyed by device label on each [`TransientStep`](crate::prelude::TransientStep). Off by default —
    /// enabling it clones the stateful devices' banks per accepted step.
    /// With it on, `Trace.i` recomputes currents of state-reading devices
    /// (`delay`/`transition`/`idt`); with it off, that read stays a loud
    /// error. When on, this is the shorthand for "record every observable
    /// on every device" — equivalent to a `probe_selection` enumerating
    /// every device's full observable catalog.
    pub record_device_state: bool,

    /// Opt-in per-step recording of the bytes of every operating-point variable of every instance (ABI §6.5), keyed by
    /// instance path and name on each kept [`TransientStep`](crate::prelude::TransientStep): the value at that accepted
    /// solution, of any layout. Off by default; a host that reads a variable from the kept steps of a run whose own
    /// observer does not see them (the orbit of a periodic steady state) turns it on.
    pub record_operating_point_variables: bool,

    /// Flow terms whose flow each kept [`TransientStep`](crate::prelude::TransientStep) carries
    /// (`TransientStep::term_value`), for a host that reads the kept steps and not a step observer. Empty by default,
    /// and then nothing more is evaluated. A term the circuit does not have fails the setup naming it.
    pub record_terms: Vec<crate::circuit::result::FlowTerm>,

    /// Per-device observable requests for selective recording.
    /// Empty by default (no selective recording — the prior all-or-nothing
    /// behavior stays controlled by `record_device_state`). When non-empty,
    /// `collect_device_banks` records only the requested observables for
    /// each device — a host running a long transient with one probe pays
    /// `O(requested)` memory, not `O(devices × steps)`. Validation
    /// (`list_observables` membership for every request) runs once at
    /// solver setup.
    pub probe_selection: crate::circuit::introspect::ProbeSelection,

    /// The default `ttol` of a crossing (docs/spec §17.3 rule 2, Appendix C.2.1): a `CROSS`
    /// watch with no `ttol` pin is located until the landing exceeds the estimated crossing by
    /// at most this, or its value is under its `etol`. Default 1 ps.
    pub ttol: f64,

    /// Which steps the result holds. `Keep::Last` takes neither `record_device_state` nor a
    /// `probe_selection` (a transient of devices refuses them at setup): with one step kept,
    /// the recording they ask for has nothing to attach to. `record_from` has nothing to act on.
    pub keep: Keep,

    /// Which steps carry a re-entry state (a transient of devices). `Reentry::LastStep` is for a
    /// run that continues from its last step only: a re-entry from any other step fails.
    pub reentry: Reentry,

    /// Whether the run ends at `stop_time` itself and not at the tick nearest it (§15): a shot of a periodic steady
    /// state, whose period is exact (§16.3). The instant of the stop's tick runs at the stop. `None` rounds the stop.
    pub exact_stop: Option<ExactStop>,

    /// The host's flags that stop the run: read after each accepted step, and once one is set the run ends there with
    /// `AnalogError::Cancelled`. `None` reads nothing.
    pub cancel: Option<CancelFlags>,

    /// The derivatives carried beside the values: each accepted step gives them with its `StepView`, each record with
    /// `Sink::record_gradient`. `None` (the default) computes none.
    pub gradients: Option<GradientRequest>,
}

impl TransientAnalysisOptions {
    /// The smallest step of a transient that gives no `dt_min`: one tick of the default resolution.
    pub const SMALLEST_STEP: f64 = 1e-15;

    /// The time of the tick of `tick` seconds nearest `seconds` (§15 T2); `seconds` with its own bits when it lies
    /// within a few ulps of that tick.
    pub fn grid_time(seconds: f64, tick: f64) -> f64 {
        let ticks = TickResolution { seconds_per_tick: tick }.count(seconds);
        let nearest = ticks.round();
        let on_grid = (ticks - nearest).abs() <= (1e-9 + ticks.abs() * 1e-13).min(0.5);
        if on_grid { seconds } else { nearest * tick }
    }

    /// Whether the largest step was written, and is not the default, the stop over 100.
    pub(super) fn writes_max_time_step(&self) -> bool {
        self.max_time_step.to_bits() != (self.stop_time / 100.0).to_bits()
    }

    /// The `dt` bounds the stepper strategy clamps into.
    pub fn step_limits(&self) -> piperine_analog_solver::convergence::StepLimits {
        // a default largest step (the stop over 100) under the smallest step is the smallest step
        let max_time_step = self.max_time_step.max(self.min_time_step);
        piperine_analog_solver::convergence::StepLimits { min_time_step: self.min_time_step, max_time_step }
    }

    /// Create transient options. The integrator is always adaptive (step
    /// controller); `dt` is the initial step size, grown/shrunk from there.
    pub fn new(stop_time: f64, time_step: f64) -> Self {
        Self {
            stop_time,
            time_step,
            min_time_step: Self::SMALLEST_STEP,
            max_steps: 2_000_000,
            max_time_step: (stop_time / 100.0),
            record_from: 0.0,
            start_time: 0.0,
            record_device_state: false,
            record_operating_point_variables: false,
            record_terms: Vec::new(),
            probe_selection: crate::circuit::introspect::ProbeSelection::new(),
            ttol: 1e-12,
            keep: Keep::Every,
            reentry: Reentry::EveryStep,
            exact_stop: None,
            cancel: None,
            gradients: None,
        }
    }

    /// Stop the run after the first accepted step at which a flag of `flags` is set.
    pub fn with_cancel(mut self, flags: impl Into<CancelFlags>) -> Self {
        self.cancel = Some(flags.into());
        self
    }

    /// Carry the derivatives `request` names.
    pub fn with_gradients(mut self, request: GradientRequest) -> Self {
        self.gradients = Some(request);
        self
    }

    /// Set which steps carry a re-entry state.
    /// Kept for a host that re-enters a transient from a state (`tests/transient_reentry.rs`).
    pub fn with_reentry(mut self, reentry: Reentry) -> Self {
        self.reentry = reentry;
        self
    }

    /// Whether every recorded step is to carry a re-entry state.
    pub(super) fn reenters_every_step(&self) -> bool {
        self.keep == Keep::Every && self.reentry == Reentry::EveryStep
    }

    /// Set which steps the result holds.
    pub fn with_keep(mut self, keep: Keep) -> Self {
        self.keep = keep;
        self
    }

    /// Set the simulation start time (restart-from-`t` semantics).
    pub fn with_start(mut self, start_time: f64) -> Self {
        self.start_time = start_time;
        self
    }

    /// Set minimum timestep
    /// Kept for a host that bounds the smallest transient step (`tests/failure_rules.rs`).
    pub fn with_min_time_step(mut self, dt_min: f64) -> Self {
        self.min_time_step = dt_min;
        self
    }

    /// Set the time-loop iteration budget (see [`Self::max_steps`]).
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps;
        self
    }

    /// Set maximum timestep
    pub fn with_max_time_step(mut self, dt_max: f64) -> Self {
        self.max_time_step = dt_max;
        self
    }

    /// Set the earliest recorded time (`TranConfig.start`).
    /// Kept for a host that records from a time on (`piperine-api` `tests/grid.rs`).
    pub fn with_record_from(mut self, record_from: f64) -> Self {
        self.record_from = record_from;
        self
    }

    /// Set the per-device observable selection. When non-empty,
    /// `collect_device_banks` records only the requested observables
    /// (instead of the full `(state, vars)` banks every step). An empty
    /// selection leaves the prior behavior in place: nothing recorded
    /// unless `record_device_state = true`. Unknown device/observable
    /// requests fail loud at solver setup.
    /// Kept for a host that selects the probes a transient records (`tests/probe_selection.rs`).
    pub fn with_probe_selection(
        mut self,
        selection: crate::circuit::introspect::ProbeSelection,
    ) -> Self {
        self.probe_selection = selection;
        self
    }
}
