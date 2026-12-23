//! Host actions of a session (X8, Q2 (a)): the host drives a top's discrete
//! `in` ports, sets a param at a time and narrows the record streams, from the library only.
//! Each action is validated when it is given, so a refusal changes nothing (`E0801` to `E0806`,
//! `docs/spec/part_viii_host.md` §23.1). An action before the run is applied at once, before the
//! analysis, in the order given; one at a later time waits for the transient, which lands on its
//! time. While a transient is suspended at `(t, n)` an action now lands at `(t, n + 1)`, and one at a
//! later time as one given before the run.
//!
//! What a timed `set` derives depends on the sets due before it, so the schedule is derived again when
//! the host sets a param of a running transient, and what changed is given to the run again: of two
//! writes of one param at one time the last given wins.

use piperine_ir::{CarrierRole, ValueType};
use piperine_solver::device_authoring::IntrospectValue;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_solver::prelude::{ActAt, LiveAction, LiveTransient, ParamValue, SetOutcome};

use crate::composite::CellShape;
use crate::leaf_input::LeafInput;
use crate::params::{Changed, Derive, Params};
use crate::pins::{CheckedPins, PinPins};

use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::RequestAnalysis;
use crate::run_control::{At, SessionCall};
use crate::session::host_carrier::HostCarrier;
use crate::session::host_write::CarrierWrite;
use crate::session::live::RunStage;
use crate::session::source::NodeSources;
use crate::session::{ParamPath, ParamTarget, Session};

/// A `set` the host scheduled at a later time, as it gave it.
#[derive(Debug, Clone)]
pub(crate) struct TimedSet {
    /// The param.
    pub path: ParamPath,
    /// Its value.
    pub value: HostValue,
    /// When, seconds.
    pub at: f64,
}

/// One param a timed `set` changes at `at`: the set's own, or one derived from it. `written` is
/// whether a device pin holds the param (a pass-through param only the table knows is not).
#[derive(Debug, Clone)]
pub(crate) struct TimedChange {
    /// The change.
    pub change: Changed,
    /// When, seconds.
    pub at: f64,
    /// Whether a device pin holds the param.
    pub written: bool,
}

impl TimedChange {
    /// The write the transient performs after the step to `at`.
    pub fn action(&self) -> HostAction {
        HostAction::Set { path: ParamPath { instance: self.change.instance.clone(), param: self.change.param.clone() }, value: self.change.scheduled(), at: self.at }
    }

    /// The write a live transient performs at `at`.
    fn live_action(&self) -> LiveAction {
        LiveAction::Set { path: self.change.instance.clone(), param: self.change.param.clone(), value: self.change.param_value() }
    }

    /// Whether `other` writes the same param at the same time.
    fn same_place(&self, other: &TimedChange) -> bool {
        self.at == other.at && self.change.instance == other.change.instance && self.change.param == other.change.param
    }

    /// What a run that was given `sent` must be given for the schedule to be `wanted`, whose sets start from `table`: each param
    /// whose value at a time is another, and each param `wanted` no longer moves at a time, with the value it holds there.
    fn resent(wanted: &[TimedChange], sent: &[TimedChange], table: &Params) -> Vec<TimedChange> {
        let last = |place: &TimedChange| wanted.iter().rev().find(|change| change.same_place(place));
        let is_last = |place: &&TimedChange| last(place).is_some_and(|found| std::ptr::eq(found, *place));
        let is_new = |change: &&TimedChange| !sent.iter().rev().find(|given| given.same_place(change)).is_some_and(|given| given.change.param_value() == change.change.param_value());
        let mut resent: Vec<TimedChange> = wanted.iter().filter(is_last).filter(is_new).cloned().collect();
        for gone in sent.iter().filter(|given| last(given).is_none()) {
            let (instance, param) = (&gone.change.instance, &gone.change.param);
            let before = wanted.iter().rev().find(|change| change.at < gone.at && &change.change.instance == instance && &change.change.param == param);
            let held = before.map(|change| change.change.clone()).or_else(|| table.standing(instance, param));
            resent.extend(held.map(|change| TimedChange { change, ..gone.clone() }));
        }
        resent
    }
}

/// A host action due after the start of a transient that runs in one call.
#[derive(Debug, Clone)]
pub(crate) enum HostAction {
    /// The discrete net `net` of the plan takes `value`.
    Drive { net: String, value: ParamValue, at: f64 },
    /// The param takes `value`.
    Set { path: ParamPath, value: IntrospectValue, at: f64 },
}

/// An action a host gave, its checks passed. A carrier is a name until the action is given to a run, whose circuit may be bound
/// another way than the one the session opened with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SessionAction {
    /// The discrete net `net` takes `value`.
    Drive { net: String, value: ParamValue },
    /// The carrier is forced to the value of `bytes`.
    Force { carrier: HostCarrier, bytes: Vec<u8> },
    /// The carrier is released.
    Release { carrier: HostCarrier },
    /// The node is held at `value` volts.
    ForceNode { node: String, value: f64 },
    /// The node is let go.
    ReleaseNode { node: String },
}

impl SessionAction {
    /// The action on a transient whose digital plan is `plan`.
    fn live(&self, plan: &DigitalPlan) -> Result<LiveAction, Failure> {
        Ok(match self {
            SessionAction::Drive { net, value } => LiveAction::Write { net: net.clone(), value: value.clone() },
            SessionAction::Force { carrier, bytes } => LiveAction::Force { place: carrier.place(plan)?, bytes: bytes.clone() },
            SessionAction::Release { carrier } => LiveAction::Release { place: carrier.place(plan)? },
            SessionAction::ForceNode { node, value } => LiveAction::ForceNode { node: node.clone(), value: *value },
            SessionAction::ReleaseNode { node } => LiveAction::ReleaseNode { node: node.clone() },
        })
    }
}

/// An action given before the run and due in it, with the name a refusal gives it.
#[derive(Debug, Clone)]
pub(crate) struct ScheduledAction {
    /// The action.
    pub action: SessionAction,
    /// When.
    pub at: ActAt,
    /// The action as a refusal names it: ``the drive of `clk` ``.
    pub named: String,
}

impl ScheduledAction {
    /// The action for a transient that runs in one call; `P0001` for a force or a release, which it does not take.
    fn whole_run(&self) -> Result<HostAction, Failure> {
        match (&self.action, self.at) {
            (SessionAction::Drive { net, value }, ActAt::Time(at)) => Ok(HostAction::Drive { net: net.clone(), value: value.clone(), at }),
            _ => Err(Failure::Host { code: "P0001", message: format!("{} is not given to a run yet: host-iii T21 writes it", self.named) }),
        }
    }
}

/// When an action takes effect, read against where the session is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ActionTime {
    /// Before the run.
    BeforeRun,
    /// At the microstep after the instant the transient is at.
    NextMicrostep,
    /// At microstep 0 of this later time, seconds.
    Later(f64),
}

impl ActionTime {
    /// The time as a live transient takes it.
    pub(crate) fn act_at(self) -> ActAt {
        match self {
            ActionTime::BeforeRun | ActionTime::NextMicrostep => ActAt::Now,
            ActionTime::Later(at) => ActAt::Time(at),
        }
    }
}

impl Session {
    /// Sets the param `path` (`<instance>.<param>`, or a leaf of a composite param) to `value` at `at`. A real is the number
    /// itself; any other value is read as the type of the param reads its text: an integer literal of the type and range, the
    /// name of a variant, `None` or a value of `T` for an `Option<T>`, a pattern for a `Logic<N>`.
    ///
    /// Before the run it binds the param before the analysis. At a later time it lands after the step to that time is
    /// accepted, so a node its behavior reads keeps its old value there. Where a transient is suspended, `At::Now` is the next
    /// microstep, and the params derived from this one follow it. `E0801` for a path that names no param, `E0803` for a
    /// structural param (at any `at`: the body is elaborated), `E0802` for a value that is not of the param's type or that its
    /// `where` refuses, `E0806` for a time already past or after the transient's stop, and for a leaf at a later time.
    pub fn set(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure> {
        self.admit(SessionCall::Set)?;
        let action = format!("the set of `{path}`");
        Session::not_before(at, &action)?;
        let (ir, top) = (self.ir(), self.ir().top().path());
        let target = match &value {
            HostValue::Real(_) => ParamTarget::resolve(ir, top, path)?,
            _ => ParamTarget::resolve_text(ir, top, path)?,
        };
        target.param.refuse_structural(ir, self.design.compiled().external_structure())?;
        let time = self.action_time(at, &action)?;
        self.refuse_kind(&target, &value)?;
        match (time, &target.leaf) {
            // a leaf of a composite param is written whole: a timed write of one leaf would need the schedule to hold the
            // bytes of the rest
            (ActionTime::Later(at), Some(_)) => {
                Err(Failure::Host { code: "E0806", message: format!("{action} is scheduled at {at:e} s: a leaf of a composite param is set before the run or where it is suspended, at no later time") })
            }
            (ActionTime::Later(at), None) => self.set_later(TimedSet { path: target.param, value, at }),
            (ActionTime::BeforeRun, _) => {
                let design = self.design.clone();
                let circuit = self.circuit.as_mut().ok_or_else(Session::ran)?;
                Session::write_value(&mut self.params, design.compiled(), circuit, design.ir(), &target, &value)
            }
            (ActionTime::NextMicrostep, _) => self.set_next(&target, &value),
        }
    }

    /// Drives the discrete `in` port `port` of the top (as written or relative to the top) with
    /// `value` at `at`: before the run the port's initial value, later a commit
    /// at microstep 0 of its time, so a reaction on its change fires then; where a transient is suspended, `At::Now` is the
    /// next microstep. A port never driven stays unknown. The port is a discrete `in` port, or a resolved port of the top,
    /// where the host's drive is the first one of the net (§4 rule 2). A `Logic<N>` takes a pattern: `N` characters of `0`,
    /// `1`, `x`, `z`, highest level first (§22.1.4).
    ///
    /// A node port that has a source (`Session::source`) takes a real: its potential jumps to it at `at` (§15.2).
    ///
    /// `E0801` for a path that names nothing, `E0804` for a carrier that is not a
    /// discrete `in` port of the top, `E0802` for a value that is not the port's type, `E0702` for a pattern with a character
    /// outside the four or of another length, `E0806`
    /// for a time already past or after the transient's stop; each leaves the session as it was.
    pub fn drive(&mut self, port: &str, value: HostValue, at: At) -> Result<(), Failure> {
        self.admit(SessionCall::Drive)?;
        let named = format!("the drive of `{port}`");
        Session::not_before(at, &named)?;
        if NodeSources::is_node_port(self.ir(), port) {
            return self.jump(port, &value, at);
        }
        let (net, value_type, resolved) = self.top_input(port)?;
        let mut bytes = CarrierWrite { ir: self.ir(), name: port, role: "port", value_type: &value_type }.bytes(&value)?;
        // a drive of a resolved net is present: its `driving` byte follows the value (ABI §4.2)
        if resolved {
            bytes.push(1);
        }
        let time = self.action_time(at, &named)?;
        let value = ParamValue::Bytes(bytes);
        if time == ActionTime::BeforeRun {
            let circuit = self.circuit.as_mut().ok_or_else(Session::ran)?;
            return circuit.write_net(&net, value).map_err(|error| Failure::Backend(format!("{named} is refused: {error}")));
        }
        self.act(SessionAction::Drive { net, value }, time, named)
    }

    /// Does `action`, whose checks passed, at `time`: a running transient takes it now, one that has not begun when it begins.
    pub(crate) fn act(&mut self, action: SessionAction, time: ActionTime, named: String) -> Result<(), Failure> {
        let at = time.act_at();
        match self.transient_mut() {
            Some(transient) => {
                let action = action.live(transient.digital_plan())?;
                Session::given(transient, &action, at, &named)
            }
            None => {
                self.actions.push(ScheduledAction { action, at, named });
                Ok(())
            }
        }
    }

    /// Gives `transient` the action `named`: `E0802` for one it refuses, `E0803` for one that needs an instance in another
    /// shape.
    fn given(transient: &mut LiveTransient, action: &LiveAction, at: ActAt, named: &str) -> Result<(), Failure> {
        let refused = |code: &'static str, why: String| Failure::Host { code, message: format!("{named} is refused: {why}") };
        match transient.act(action, at) {
            Ok(SetOutcome::Committed) => Ok(()),
            Ok(SetOutcome::Refused { reason }) => Err(refused("E0802", reason)),
            Ok(SetOutcome::Reshape { instance }) => Err(refused("E0803", format!("it would need instance {instance} in another shape"))),
            Err(error) => Err(Failure::Backend(format!("{named} is refused: {error}"))),
        }
    }

    /// Gives `transient`, which has not begun, everything the host scheduled before the run, and gives back what the timed sets
    /// change: a param no net holds is read from there.
    pub(crate) fn hand_actions(&mut self, transient: &mut LiveTransient) -> Result<Vec<TimedChange>, Failure> {
        let changes = Session::timed_changes(&self.params, self.design.compiled(), self.ir(), &*transient, &self.timed_sets)?;
        for scheduled in std::mem::take(&mut self.actions) {
            let action = scheduled.action.live(transient.digital_plan())?;
            Session::given(transient, &action, scheduled.at, &scheduled.named)?;
        }
        self.timed_sent = Session::send(transient, &changes, &[], &self.params)?;
        Ok(changes)
    }

    /// The scheduled actions as the runner of a transient in one call takes them, and what its timed sets change.
    pub(crate) fn whole_run_actions(&mut self, pins: &dyn PinPins) -> Result<(Vec<HostAction>, Vec<TimedChange>), Failure> {
        let changes = Session::timed_changes(&self.params, self.design.compiled(), self.ir(), pins, &self.timed_sets)?;
        let mut actions = self.actions.iter().map(ScheduledAction::whole_run).collect::<Result<Vec<_>, Failure>>()?;
        self.actions.clear();
        actions.extend(changes.iter().filter(|change| change.written).map(TimedChange::action));
        Ok((actions, changes))
    }

    /// Gives `transient`, which was given `sent`, what makes its schedule `wanted`, each write a device pin holds at its time;
    /// everything it was given by then is the result. A write that is not wanted any more stays there, so the next schedule
    /// gives it the value held then.
    fn send(transient: &mut LiveTransient, wanted: &[TimedChange], sent: &[TimedChange], table: &Params) -> Result<Vec<TimedChange>, Failure> {
        let resent = TimedChange::resent(wanted, sent, table);
        for change in resent.iter().filter(|change| change.written) {
            Session::given(transient, &change.live_action(), ActAt::Time(change.at), &format!("the set of `{}`", change.change.label()))?;
        }
        let stale = resent.into_iter().filter(|change| !wanted.iter().any(|found| found.same_place(change)));
        Ok(wanted.iter().cloned().chain(stale).collect())
    }

    /// Takes the timed sets that are due by the instant the transient is at into the table of params, which then holds the
    /// values of now, and out of the schedule. Called after each stop of a run, before anything reads a param.
    pub(crate) fn take_due_sets(&mut self) -> Result<(), Failure> {
        let Some(transient) = self.transient() else { return Ok(()) };
        let (now, resolution) = (transient.at().tick.0, transient.digital_plan().resolution);
        let is_due = |at: f64| resolution.tick_of(at).is_ok_and(|tick| tick.0 <= now);
        let (mut due, later): (Vec<TimedSet>, Vec<TimedSet>) = self.timed_sets.iter().cloned().partition(|set| is_due(set.at));
        due.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut table = self.params.clone();
        for set in &due {
            let changes = Session::changes_of(&table, self.design.compiled(), self.ir(), &set.path, &set.value)?;
            table.apply(&changes);
        }
        self.timed_sent.retain(|change| !is_due(change.at));
        self.timed_sets = later;
        self.params = table;
        Ok(())
    }

    /// A `set` due at a later time: the values a timed set derives depend on every other set due before it, whatever the order
    /// the host gave them, so the whole schedule is derived again with this one in it, and the call is refused when any of it
    /// is.
    fn set_later(&mut self, set: TimedSet) -> Result<(), Failure> {
        self.take_due_sets()?;
        let mut sets = self.timed_sets.clone();
        sets.push(set);
        let params = self.params.clone();
        self.schedule(params, sets)
    }

    /// A `set` at the next microstep of a suspended transient: checked whole first, with the later sets derived from the values
    /// it leaves, then written.
    fn set_next(&mut self, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        self.take_due_sets()?;
        let design = self.design.clone();
        let RunStage::Live(run) = &mut self.stage else { return Err(Session::ran()) };
        let mut table = self.params.clone();
        Session::write_value(&mut table, design.compiled(), &mut CheckedPins(&run.transient), design.ir(), target, value)?;
        Session::timed_changes(&table, design.compiled(), design.ir(), &run.transient, &self.timed_sets)?;
        Session::write_value(&mut self.params, design.compiled(), &mut run.transient, design.ir(), target, value)?;
        self.schedule(table, self.timed_sets.clone())
    }

    /// Takes `sets` as the schedule of the timed sets over the values of `table`: refused, with nothing changed, when what one
    /// derives is refused; a running transient is given what changed.
    fn schedule(&mut self, table: Params, sets: Vec<TimedSet>) -> Result<(), Failure> {
        let design = self.design.clone();
        let pins: &dyn PinPins = match (&self.stage, &self.circuit) {
            (RunStage::Live(run), _) => &run.transient,
            (_, Some(circuit)) => circuit,
            _ => return Err(Session::ran()),
        };
        let changes = Session::timed_changes(&table, design.compiled(), design.ir(), pins, &sets)?;
        if let RunStage::Live(run) = &mut self.stage {
            self.timed_sent = Session::send(&mut run.transient, &changes, &self.timed_sent, &table)?;
        }
        self.timed_sets = sets;
        self.params = table;
        Ok(())
    }

    /// Writes `value` to `target` through `pins` and into `table`, with what derives from it.
    fn write_value(table: &mut Params, derive: &dyn Derive, pins: &mut dyn PinPins, ir: &piperine_ir::Ir, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        match (&target.leaf, value) {
            (Some(leaf), HostValue::Real(real)) => Session::set_leaf(table, derive, pins, &target.param, leaf, &LeafInput::Number(*real)),
            (Some(leaf), other) => Session::set_leaf(table, derive, pins, &target.param, leaf, &LeafInput::Text(other.shown())),
            (None, HostValue::Real(real)) => Session::set_param(table, derive, pins, &target.param, *real),
            (None, other) => Session::set_text_param(table, derive, pins, ir, &target.param, &other.shown()),
        }
    }

    /// `E0802` for a number the type of the param cannot take, and for a pattern given to what is no `Logic<N>`, whose text
    /// would read as a number.
    fn refuse_kind(&self, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        let (instance, param) = (&target.param.instance, &target.param.param);
        match value {
            HostValue::Real(real) if target.leaf.is_none() => self.params.refuse_unfit(instance, param, *real),
            HostValue::Pattern(pattern) => {
                let declared = self.ir().instance_at(instance).and_then(|found| found.body().params().iter().find(|declared| &declared.name == param));
                let logic = declared.and_then(|declared| CellShape::of(self.ir(), &declared.value_type)).and_then(|shape| shape.logic_planes());
                if target.leaf.is_none() && logic.is_some() {
                    return Ok(());
                }
                Err(Failure::Host { code: "E0802", message: format!("`{}` refuses the value `{pattern}`: a four-state pattern is a value of `Logic<N>`", target.label()) })
            }
            _ => Ok(()),
        }
    }

    /// What every timed `set` of `sets` changes, in time order (the order given between equal
    /// times): each is derived against `table` as it is at its time, the sets due before it
    /// applied, and each changed param is checked against the param's `where` on `pins`
    /// (`E0802`). The first set's own param comes first among its changes.
    pub(crate) fn timed_changes(table: &Params, derive: &dyn Derive, ir: &piperine_ir::Ir, pins: &dyn PinPins, sets: &[TimedSet]) -> Result<Vec<TimedChange>, Failure> {
        let mut ordered: Vec<&TimedSet> = sets.iter().collect();
        ordered.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut working = table.clone();
        let mut scheduled = Vec::new();
        for set in ordered {
            let changes = Session::changes_of(&working, derive, ir, &set.path, &set.value)?;
            let absorbed = working.absorbs(&set.path.instance, &set.path.param);
            for change in &changes {
                let written = !Session::unwritten(pins, change, absorbed);
                if written {
                    let refused = |error| Failure::Host { code: "E0802", message: format!("`{}` refuses the value {}: {error}", change.label(), change.shown()) };
                    pins.check(&change.instance, &change.param, &change.param_value()).map_err(refused)?;
                }
                scheduled.push(TimedChange { change: change.clone(), at: set.at, written });
            }
            working.apply(&changes);
        }
        Ok(scheduled)
    }

    /// Narrows the session's record streams to those `streams` name (a stream's name, or one
    /// stream's full path), before the run: only their records reach the sink. `E0801` for a
    /// name that matches no stream, `E0805` once the session has run.
    pub fn subscribe(&mut self, streams: &[&str]) -> Result<(), Failure> {
        self.admit(SessionCall::Subscribe).map_err(|refused| match refused {
            Failure::Host { code: "E0805", .. } => Failure::Host { code: "E0805", message: format!("the session has run: it cannot subscribe to {} now", streams.join(", ")) },
            other => other,
        })?;
        let entries: Vec<String> = streams.iter().map(|s| s.to_string()).collect();
        self.streams.keep(&entries)
    }

    /// Reports that the session has already run and another must be opened.
    pub(crate) fn ran() -> Failure {
        Failure::Backend("this session has already run: open another".into())
    }

    /// `E0806` for a time before the start of a run.
    pub(crate) fn not_before(at: At, action: &str) -> Result<(), Failure> {
        match at {
            At::Time(time) if time < 0.0 || time.is_nan() => Err(Session::past(time, action)),
            _ => Ok(()),
        }
    }

    /// `E0806` for an action at `time`, which is over.
    fn past(time: f64, action: &str) -> Failure {
        Failure::Host { code: "E0806", message: format!("{action} is scheduled at {time:e} s, a time already past") }
    }

    /// When an action given `at` takes effect. Before the run a time waits for a transient to land on it, up to the run's stop
    /// (`E0806` past it: the run never reaches it); any other analysis has no such time (`P0010`). In a run `At::Start`, a time
    /// before the instant it is at and one after its stop are `E0806`, and the instant's own time is now.
    pub(crate) fn action_time(&self, at: At, action: &str) -> Result<ActionTime, Failure> {
        let Some(transient) = self.transient() else {
            return self.time_before_the_run(at, action);
        };
        let time = match at {
            At::Now => return Ok(ActionTime::NextMicrostep),
            At::Start => return Err(Failure::Host { code: "E0806", message: format!("{action} is given for the start of a run that has begun") }),
            At::Time(time) => time,
        };
        self.refuse_after_the_stop(time, action)?;
        let now = transient.at().tick.0;
        let tick = transient.digital_plan().resolution.tick_of(time).map_err(|error| Failure::Host { code: "E0806", message: format!("{action} is scheduled at {time:e} s: {error}") })?;
        match tick.0.cmp(&now) {
            std::cmp::Ordering::Less => Err(Session::past(time, action)),
            std::cmp::Ordering::Equal => Ok(ActionTime::NextMicrostep),
            std::cmp::Ordering::Greater => Ok(ActionTime::Later(time)),
        }
    }

    /// [`Session::action_time`] for a session that has not run.
    fn time_before_the_run(&self, at: At, action: &str) -> Result<ActionTime, Failure> {
        let time = match at {
            At::Time(time) if time > 0.0 => time,
            _ => return Ok(ActionTime::BeforeRun),
        };
        self.refuse_after_the_stop(time, action)?;
        match &self.spec().analysis {
            RequestAnalysis::Transient { .. } => Ok(ActionTime::Later(time)),
            other => Err(Failure::Host { code: "P0010", message: format!("{action} is scheduled at {time:e} s: only a `transient` run has a time to land on, this run is `{}`", other.name()) }),
        }
    }

    /// `E0806` for a time after the stop of the transient: the run never reaches it.
    fn refuse_after_the_stop(&self, time: f64, action: &str) -> Result<(), Failure> {
        let Some(stop) = self.stop_time().filter(|stop| time > *stop) else { return Ok(()) };
        let way_out = if matches!(self.state(), crate::run_control::SessionState::Finished(_)) { ": move the stop with `continue_to` first" } else { ": the run never reaches it" };
        Err(Failure::Host { code: "E0806", message: format!("{action} is scheduled at {time:e} s, after the run's stop at {stop:e} s{way_out}") })
    }

    /// The plan's net, the type held and whether the net is a resolved drive net (its layout ends in the `driving` byte) of the discrete
    /// `in` port, or the resolved port, of the top `port` names.
    fn top_input(&self, port: &str) -> Result<(String, ValueType, bool), Failure> {
        let ir = self.ir();
        let top = ir.top().path();
        let short = port.strip_prefix(&format!("{top}.")).unwrap_or(port);
        // an internal carrier is no name of the design: the host holds no drive of it and names it not
        let carrier = ir.top().body().carriers().iter().find(|c| c.name == short && c.role != CarrierRole::Internal);
        match carrier {
            Some(c) if c.role == CarrierRole::In => {
                let path = format!("{top}.{short}");
                let net = ir.net_at(&path).ok_or_else(|| Failure::Backend(format!("the top's port `{short}` has no net")))?;
                Ok((path, net.value_type().clone(), false))
            }
            // the top's resolved port: the host holds the first drive of its net (§4 rule 2), a drive net of the driven type
            Some(c) if matches!(c.role, CarrierRole::Resolved { .. }) => {
                let path = format!("{top}.{short}");
                let host = ir.net_at(&path).and_then(|net| net.resolution()).and_then(|resolution| {
                    let first = resolution.holders.first().filter(|holder| holder.is_none())?;
                    resolution.drives.first().filter(|_| first.is_none()).map(|drive| (ir.net(*drive).path().to_string(), resolution.driven.clone(), true))
                });
                host.ok_or_else(|| Failure::Host { code: "E0804", message: format!("`{port}` is a resolved port of the top that nothing resolves: the host holds no drive of it") })
            }
            Some(c) => Err(Failure::Host { code: "E0804", message: format!("`{port}` is {} of the top, not an `in` port: the host holds no drive of it", if c.role == CarrierRole::Out { "an `out` port" } else { "a signal" }) }),
            None if [port.to_string(), format!("{top}.{port}")].iter().any(|p| ir.net_at(p).is_some() || ir.node_at(p).is_some()) => {
                Err(Failure::Host { code: "E0804", message: format!("`{port}` is not a discrete `in` port of the top `{top}`: the host holds no drive of it") })
            }
            None => Err(Failure::Host { code: "E0801", message: format!("`{port}` names no carrier of the design") }),
        }
    }
}
